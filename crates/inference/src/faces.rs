//! The face tool's install: checking its two files, converting the restorer's checkpoint, and registering it with the
//! shared client; and finding the face finder beside it. Downloading them is [`crate::download`]'s.

use crate::download::{Downloadable, check, files};
use crate::feature::{FACE_DETECTOR_FILE, FACE_FILE, FACE_FOLDER, FACE_WEIGHTS_FILE, face_feature};
use crate::{Inference, InferenceError};
use craft_ai_client::{AiClient, ToolDesk};
use craft_ai_native::secrets::EnvStore;
use craft_ai_native::shared::SharedStore;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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

impl Inference {
    /// The folder the face tool's files go to.
    fn face_folder(&self) -> PathBuf {
        self.models.join(FACE_FOLDER)
    }

    /// Installs GFPGAN from its checkpoint at `pth` (`GFPGANv1.4.pth`), with the face finder
    /// (`face_detection_yunet_2023mar.onnx`) in the same folder: both are checked against the published files, copied
    /// into the models folder when they are elsewhere, the checkpoint converted to safetensors (without executing it)
    /// and loaded on the graphics card, and the face tool registered with the shared client. The tool is bound to it
    /// only if nothing else was chosen.
    pub fn install_faces_from(&self, pth: &Path) -> Result<FacesInstalled, InferenceError> {
        let install = InferenceError::Install;
        let files = files(Downloadable::Faces)?;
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
