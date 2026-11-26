//! The face tool's files: what downloading them means (their terms), fetching them from their publishers once the
//! person accepts, checking them, converting the restorer's checkpoint, and registering it with the shared client.

use crate::feature::{FACE_DETECTOR_FILE, FACE_FILE, FACE_FOLDER, FACE_WEIGHTS_FILE, face_feature};
use crate::{Inference, InferenceError};
use craft_ai_client::{AiClient, ModelDownloadConfig, ModelDownloader, SetupPhase, ToolDesk};
use craft_ai_features::ModelFile;
use craft_ai_native::secrets::EnvStore;
use craft_ai_native::shared::SharedStore;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// The terms one file comes with, as its publisher states them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terms {
    /// The file's name.
    pub file: String,
    /// Its size in bytes.
    pub bytes: u64,
    /// Where it comes from (the site, never more of the address than the person needs).
    pub host: String,
    /// The licence's name, as the publisher states it (or that none is stated).
    pub licence: String,
    /// Where to read it.
    pub url: Option<String>,
    /// What the person should know that the name does not say.
    pub note: Option<String>,
    /// Whether the person must accept these terms before the file is downloaded.
    pub accept_required: bool,
}

/// What the face tool's download fetches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceDownload {
    /// Each file and its terms.
    pub files: Vec<Terms>,
    /// The bytes to fetch in all.
    pub bytes: u64,
}

/// What a face install did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacesInstalled {
    /// The model's name for people.
    pub model: String,
    /// The weights file the runner loads.
    pub weights: PathBuf,
    /// Whether the face tool now uses it (false when another model was already chosen, which is left alone).
    pub bound: bool,
}

/// The site a download address names.
fn host(url: &str) -> String {
    url.split_once("://").map_or(url, |(_, rest)| rest).split('/').next().unwrap_or_default().to_owned()
}

/// The face tool's files.
fn files() -> Result<Vec<ModelFile>, InferenceError> {
    let feature = face_feature().map_err(InferenceError::Setup)?;
    feature.locals.into_iter().next().map(|l| l.models).ok_or_else(|| InferenceError::Setup("the face tool lists no files".to_owned()))
}

/// What downloading the face tool fetches, and on what terms.
pub fn face_download() -> Result<FaceDownload, InferenceError> {
    let files = files()?;
    let bytes = files.iter().map(|f| f.size_bytes).sum();
    let files = files
        .into_iter()
        .map(|f| Terms {
            host: host(&f.source.url()),
            file: f.filename,
            bytes: f.size_bytes,
            licence: f.licence.name,
            url: f.licence.url,
            note: f.licence.note,
            accept_required: f.licence.accept_required,
        })
        .collect();
    Ok(FaceDownload { files, bytes })
}

/// The SHA-256 of the file at `path`, lowercase hex.
fn sha256(path: &Path) -> Result<String, InferenceError> {
    let mut file = std::fs::File::open(path).map_err(|e| InferenceError::Install(format!("{} could not be read: {}", file_name(path), e.kind())))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buffer).map_err(|e| InferenceError::Install(format!("{} could not be read: {}", file_name(path), e.kind())))?;
        if n == 0 {
            break;
        }
        hasher.update(buffer.get(..n).unwrap_or_default());
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// Checks `path` against `file`'s size and SHA-256.
fn check(path: &Path, file: &ModelFile) -> Result<(), InferenceError> {
    let len = std::fs::metadata(path).map_err(|_| InferenceError::Install(format!("{} is missing", file.filename)))?.len();
    if len != file.size_bytes {
        return Err(InferenceError::Install(format!("{} is {len} bytes, not the {} its publisher released", file.filename, file.size_bytes)));
    }
    if sha256(path)? != file.sha256 {
        return Err(InferenceError::Install(format!("{} is not the file its publisher released (its fingerprint differs)", file.filename)));
    }
    Ok(())
}

impl Inference {
    /// The folder the face tool's files go to.
    fn face_folder(&self) -> PathBuf {
        self.models.join(FACE_FOLDER)
    }

    /// Downloads the face tool's files from their publishers into the models folder, checks each against its size and
    /// SHA-256, and installs them ([`Inference::install_faces_from`]). Refused unless `accepted`: GFPGAN's terms must be
    /// accepted first. Files already there and correct are not fetched again. `progress(done, total)` is in bytes over
    /// every file.
    pub fn download_faces(&self, accepted: bool, cancel: &AtomicBool, progress: &mut dyn FnMut(u64, u64)) -> Result<FacesInstalled, InferenceError> {
        let files = files()?;
        if files.iter().any(|f| f.licence.accept_required) && !accepted {
            return Err(InferenceError::Install("accept the face model's terms before downloading it".to_owned()));
        }
        let folder = self.face_folder();
        std::fs::create_dir_all(&folder).map_err(|e| InferenceError::Install(format!("the models folder could not be made: {}", e.kind())))?;
        let total: u64 = files.iter().map(|f| f.size_bytes).sum();
        let downloader = ModelDownloader::new(ModelDownloadConfig::default());
        let mut before = 0u64;
        for file in &files {
            let path = folder.join(&file.filename);
            if check(&path, file).is_err() {
                // A wrong file of the right size would be taken as it is; it goes first.
                if path.is_file() {
                    std::fs::remove_file(&path).map_err(|e| InferenceError::Install(format!("{} could not be replaced: {}", file.filename, e.kind())))?;
                }
                let mut report = |p: craft_ai_client::SetupProgress| {
                    if p.phase == SetupPhase::Downloading {
                        progress(before + p.done.min(file.size_bytes), total);
                    }
                };
                downloader.fetch(file, &folder, None, cancel, &mut report).map_err(|e| InferenceError::Install(format!("{}: {e}", file.filename)))?;
                check(&path, file)?;
            }
            before += file.size_bytes;
            progress(before, total);
        }
        self.install_faces_from(&folder.join(FACE_FILE))
    }

    /// Installs GFPGAN from its checkpoint at `pth` (`GFPGANv1.4.pth`), with the face finder
    /// (`face_detection_yunet_2023mar.onnx`) in the same folder: both are checked against the published files, copied
    /// into the models folder when they are elsewhere, the checkpoint converted to safetensors (without executing it)
    /// and loaded on the graphics card, and the face tool registered with the shared client. The tool is bound to it
    /// only if nothing else was chosen.
    pub fn install_faces_from(&self, pth: &Path) -> Result<FacesInstalled, InferenceError> {
        let install = InferenceError::Install;
        let files = files()?;
        let source = pth.parent().ok_or_else(|| install("the checkpoint has no folder".to_owned()))?;
        let folder = self.face_folder();
        std::fs::create_dir_all(&folder).map_err(|e| install(format!("the models folder could not be made: {}", e.kind())))?;
        let same = |a: &Path, b: &Path| std::path::absolute(a).ok().is_some_and(|a| std::path::absolute(b).ok().is_some_and(|b| a == b));
        for file in &files {
            let from = if file.filename == FACE_FILE { pth.to_path_buf() } else { source.join(&file.filename) };
            if !from.is_file() {
                return Err(install(format!("{} must be beside the checkpoint (or download the face model in RePixel)", file.filename)));
            }
            check(&from, file)?;
            let to = folder.join(&file.filename);
            if !same(&from, &to) {
                let partial = to.with_extension("partial");
                std::fs::copy(&from, &partial).map_err(|e| install(format!("{} could not be copied: {}", file.filename, e.kind())))?;
                std::fs::rename(&partial, &to).map_err(|e| install(format!("{} could not be put in place: {}", file.filename, e.kind())))?;
            }
        }
        if !repixel_upscale_burn::graphics_card_answers() {
            return Err(install("the face model needs a graphics card, and none answered".to_owned()));
        }
        let weights = std::path::absolute(folder.join(FACE_WEIGHTS_FILE)).map_err(|e| install(e.kind().to_string()))?;
        repixel_upscale_candle::face_pth_to_safetensors(&folder.join(FACE_FILE), &weights).map_err(|e| install(e.to_string()))?;
        repixel_upscale_burn::LoadedBurn::load_as(&weights, repixel_upscale_burn::Kind::Gfpgan).map_err(|e| install(e.to_string()))?;
        let feature = face_feature().map_err(install)?;
        let desk_client = AiClient::new(self.app.clone(), SharedStore::new(&self.store), Arc::new(EnvStore::new()));
        let desk = ToolDesk::new(desk_client, SharedStore::new(&self.store), None);
        let enabled = desk.enable_native_with(&feature, repixel_upscale_burn::ENGINE, &weights).map_err(|e| install(e.to_string()))?;
        Ok(FacesInstalled { model: repixel_upscale_burn::FACE_LABEL.to_owned(), weights, bound: enabled.bound })
    }

    /// The face finder's file, beside the face model the face tool uses.
    pub fn face_detector(&self) -> Result<PathBuf, InferenceError> {
        let weights = self
            .client
            .local_file_for(&self.faces, repixel_upscale_burn::ENGINE)
            .map_err(|e| InferenceError::Run(e.to_string()))?
            .ok_or_else(|| InferenceError::Run("no face model is installed".to_owned()))?;
        let detector = weights.with_file_name(FACE_DETECTOR_FILE);
        if detector.is_file() {
            Ok(detector)
        } else {
            Err(InferenceError::Run(format!("the face finder ({FACE_DETECTOR_FILE}) is missing beside the face model")))
        }
    }
}
