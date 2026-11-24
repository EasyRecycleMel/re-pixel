//! The engine: state, services, the command dispatcher and the event queue.

use crate::commands::{Availability, Command, Outcome, Skipped};
use crate::error::EngineError;
use crate::events::Event;
use crate::services::{ProbedImage, Services};
use crate::state::{ImageEntry, State};
use repixel_core::{ComparisonMode, ImageId, ScaleRequest};
use std::path::{Path, PathBuf};

/// The most entries `file.open_folder` looks at, so a huge folder cannot stall the session.
const MAX_FOLDER_ENTRIES: usize = 10_000;

const NO_DECODER: &str = "this build has no image decoder installed";

/// The application engine. One per session (one desktop window, one CLI invocation, one MCP server).
pub struct Engine {
    state: State,
    services: Services,
    events: Vec<Event>,
    next_image: u64,
}

impl Engine {
    /// An engine with an empty queue and default settings.
    pub fn new(services: Services) -> Self {
        Engine { state: State::default(), services, events: Vec::new(), next_image: 1 }
    }

    /// The current state.
    pub fn state(&self) -> &State {
        &self.state
    }

    /// Whether `command` can run now; `Err` says why not. The interface greys out what this refuses.
    pub fn check(&self, command: &Command) -> Result<(), EngineError> {
        if command.info().needs_selection && self.state.selected_image().is_none() {
            return Err(EngineError::NoSelection);
        }
        if matches!(command, Command::FileOpen { .. } | Command::FileOpenFolder { .. }) && self.services.probe.is_none() {
            return Err(EngineError::Unavailable { command: command.id(), reason: NO_DECODER });
        }
        Ok(())
    }

    /// Runs `command`. On `Err` the state is unchanged and no event is emitted.
    pub fn execute(&mut self, command: Command) -> Result<Outcome, EngineError> {
        self.check(&command)?;
        match command {
            Command::FileOpen { paths } => self.open(paths),
            Command::FileOpenFolder { path } => self.open_folder(&path),
            Command::ImageInspect { id } => self.state.image(id).map(|i| Outcome::Image { image: i.summary() }).ok_or(EngineError::UnknownImage(id)),
            Command::ImageList => Ok(Outcome::Images { images: self.state.images.iter().map(ImageEntry::summary).collect(), selected: self.state.selected }),
            Command::ImageSelect { id } => self.select(id),
            Command::ImageRemove { id } => self.remove(id),
            Command::EnhanceSetScale { request } => self.set_scale(request),
            Command::EnhanceOutputSize => self.output_size(),
            Command::ModelsStatus => Ok(self.models_status()),
            Command::ViewSetComparison { mode } => self.set_comparison(mode),
        }
    }

    /// Parses a command's JSON form and runs it.
    pub fn execute_json(&mut self, json: &str) -> Result<Outcome, EngineError> {
        self.execute(Command::from_json(json)?)
    }

    /// The events since the last call, oldest first.
    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// Probes every path first and adds them only if all can be opened, so a failed open changes nothing.
    fn open(&mut self, paths: Vec<PathBuf>) -> Result<Outcome, EngineError> {
        let Some(probe) = self.services.probe.as_deref() else {
            return Err(EngineError::Unavailable { command: "file.open", reason: NO_DECODER });
        };
        let mut probed = Vec::with_capacity(paths.len());
        for path in paths {
            let info = probe.probe(&path).map_err(|e| EngineError::Open { file: file_name(&path), reason: e.0 })?;
            probed.push((path, info));
        }
        Ok(Outcome::Opened { images: self.add(probed), skipped: Vec::new() })
    }

    /// Opens the supported images directly inside `folder`, in file-name order, and reports the rest.
    fn open_folder(&mut self, folder: &Path) -> Result<Outcome, EngineError> {
        let Some(probe) = self.services.probe.as_deref() else {
            return Err(EngineError::Unavailable { command: "file.open_folder", reason: NO_DECODER });
        };
        let entries = std::fs::read_dir(folder).map_err(|e| EngineError::Open { file: file_name(folder), reason: e.kind().to_string() })?;
        let mut files: Vec<PathBuf> = entries.filter_map(Result::ok).take(MAX_FOLDER_ENTRIES).map(|e| e.path()).filter(|p| p.is_file()).collect();
        files.sort();
        let mut probed = Vec::new();
        let mut skipped = Vec::new();
        for path in files {
            match probe.probe(&path) {
                Ok(info) => probed.push((path, info)),
                Err(e) => skipped.push(Skipped { name: file_name(&path), reason: e.0 }),
            }
        }
        Ok(Outcome::Opened { images: self.add(probed), skipped })
    }

    /// Adds probed images to the queue and selects the first when nothing was selected.
    fn add(&mut self, probed: Vec<(PathBuf, ProbedImage)>) -> Vec<crate::state::ImageSummary> {
        let mut opened = Vec::with_capacity(probed.len());
        for (path, info) in probed {
            let id = ImageId::new(self.next_image);
            self.next_image += 1;
            let entry = ImageEntry {
                id,
                path,
                dimensions: info.dimensions,
                format: info.format,
                file_bytes: info.file_bytes,
                bits_per_sample: info.bits_per_sample,
                color_model: info.color_model,
                has_alpha: info.has_alpha,
            };
            opened.push(entry.summary());
            self.state.images.push(entry);
        }
        if !opened.is_empty() {
            self.events.push(Event::ImagesChanged);
            if self.state.selected.is_none() {
                self.state.selected = opened.first().map(|s| s.id);
                self.events.push(Event::SelectionChanged { selected: self.state.selected });
            }
        }
        opened
    }

    fn select(&mut self, id: ImageId) -> Result<Outcome, EngineError> {
        if self.state.image(id).is_none() {
            return Err(EngineError::UnknownImage(id));
        }
        if self.state.selected != Some(id) {
            self.state.selected = Some(id);
            self.events.push(Event::SelectionChanged { selected: Some(id) });
        }
        Ok(Outcome::Done)
    }

    /// Removes `id`. If it was selected, its successor in the queue is selected, else its predecessor.
    fn remove(&mut self, id: ImageId) -> Result<Outcome, EngineError> {
        let Some(index) = self.state.images.iter().position(|i| i.id == id) else {
            return Err(EngineError::UnknownImage(id));
        };
        self.state.images.remove(index);
        self.events.push(Event::ImagesChanged);
        if self.state.selected == Some(id) {
            let next = self.state.images.get(index).or_else(|| index.checked_sub(1).and_then(|i| self.state.images.get(i)));
            self.state.selected = next.map(|i| i.id);
            self.events.push(Event::SelectionChanged { selected: self.state.selected });
        }
        Ok(Outcome::Done)
    }

    fn set_scale(&mut self, request: ScaleRequest) -> Result<Outcome, EngineError> {
        request.validate()?;
        if self.state.scale != request {
            self.state.scale = request;
            self.events.push(Event::SettingsChanged);
        }
        Ok(Outcome::Done)
    }

    fn output_size(&self) -> Result<Outcome, EngineError> {
        let image = self.state.selected_image().ok_or(EngineError::NoSelection)?;
        let target = self.state.scale.target_for(image.dimensions)?;
        Ok(Outcome::OutputSize { source: image.dimensions, target })
    }

    fn models_status(&self) -> Outcome {
        use repixel_inference::UpscaleStatus;
        let upscale = match self.services.inference.as_ref().map(repixel_inference::Inference::upscale_status) {
            Some(UpscaleStatus::Ready { connection, model }) => Availability::Ready { connection, model },
            Some(UpscaleStatus::Unavailable { reason }) => Availability::Unavailable { reason },
            None => Availability::Unavailable { reason: "the shared AI layer is not set up in this session".to_owned() },
        };
        Outcome::ModelsStatus { upscale }
    }

    fn set_comparison(&mut self, mode: ComparisonMode) -> Result<Outcome, EngineError> {
        if self.state.comparison != mode {
            self.state.comparison = mode;
            self.events.push(Event::ViewChanged);
        }
        Ok(Outcome::Done)
    }
}

/// The file name for reports; never the full path.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| "(no file name)".to_owned(), |n| n.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::{ImageProbe, ProbeError, ProbedImage};
    use repixel_core::Dimensions;
    use std::path::Path;

    /// Probes by file name: `w x h.png` opens at that size, anything else fails.
    struct NameProbe;

    impl ImageProbe for NameProbe {
        fn probe(&self, path: &Path) -> Result<ProbedImage, ProbeError> {
            let stem = path.file_stem().and_then(|s| s.to_str()).ok_or_else(|| ProbeError("no name".into()))?;
            let (w, h) = stem.split_once('x').ok_or_else(|| ProbeError("not an image".into()))?;
            let w: u32 = w.parse().map_err(|_| ProbeError("bad width".into()))?;
            let h: u32 = h.parse().map_err(|_| ProbeError("bad height".into()))?;
            let dimensions = Dimensions::new(w, h).map_err(|e| ProbeError(e.to_string()))?;
            Ok(ProbedImage::new(dimensions, "png"))
        }
    }

    fn engine_with(names: &[&str]) -> Engine {
        let mut e = Engine::new(Services::none().with_probe(NameProbe));
        e.execute(Command::FileOpen { paths: names.iter().map(|n| PathBuf::from(format!("/photos/{n}"))).collect() }).unwrap();
        e.drain_events();
        e
    }

    /// Writes a real `w × h` PNG named `<stem>-t.png` into `dir` through the shared encoder.
    fn real_png(dir: &Path, stem: &str, w: u32, h: u32) -> PathBuf {
        let pixels = repixel_image_io::DisplayImage::from_rgba(Dimensions::new(w, h).unwrap(), vec![90; (w * h * 4) as usize]).unwrap();
        let spec = repixel_core::ExportSpec { format: repixel_core::ExportFormat::Png, suffix: "-t".into() };
        repixel_image_io::write_export(&pixels, &spec, &dir.join(format!("{stem}.png")), dir).unwrap().path
    }

    #[test]
    fn a_folder_opens_its_images_in_name_order_and_reports_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        real_png(dir.path(), "b", 3, 2);
        real_png(dir.path(), "a", 5, 4);
        std::fs::write(dir.path().join("notes.txt"), "hello").unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        let mut e = Engine::new(Services::standard(None));
        let Outcome::Opened { images, skipped } = e.execute(Command::FileOpenFolder { path: dir.path().into() }).unwrap() else { panic!() };
        assert_eq!(images.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["a-t.png", "b-t.png"]);
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].name, "notes.txt");
        assert!(!skipped[0].reason.contains(&*dir.path().to_string_lossy()), "reports carry no paths");
    }

    #[test]
    fn inspect_reports_what_the_header_says() {
        let dir = tempfile::tempdir().unwrap();
        let path = real_png(dir.path(), "x", 7, 3);
        let mut e = Engine::new(Services::standard(None));
        let Outcome::Opened { images, .. } = e.execute(Command::FileOpen { paths: vec![path.clone()] }).unwrap() else { panic!() };
        let Outcome::Image { image } = e.execute(Command::ImageInspect { id: images[0].id }).unwrap() else { panic!() };
        assert_eq!((image.width, image.height, image.format.as_str()), (7, 3, "png"));
        assert_eq!(image.file_bytes, std::fs::metadata(&path).unwrap().len());
        assert_eq!(image.has_alpha, Some(true));
        assert!(matches!(e.execute(Command::ImageInspect { id: ImageId::new(99) }), Err(EngineError::UnknownImage(_))));
    }

    #[test]
    fn open_without_a_decoder_is_unavailable_not_faked() {
        let mut e = Engine::new(Services::none());
        let r = e.execute(Command::FileOpen { paths: vec!["a.png".into()] });
        assert!(matches!(r, Err(EngineError::Unavailable { command: "file.open", .. })));
        assert!(e.state().images.is_empty());
    }

    #[test]
    fn open_adds_and_selects_the_first() {
        let mut e = Engine::new(Services::none().with_probe(NameProbe));
        let out = e.execute(Command::FileOpen { paths: vec!["/p/100x50.png".into(), "/p/20x10.png".into()] }).unwrap();
        let Outcome::Opened { images, .. } = out else { panic!("{out:?}") };
        assert_eq!(images.len(), 2);
        assert_eq!(images[0].name, "100x50.png");
        assert_eq!(e.state().selected, Some(images[0].id));
        assert_eq!(e.drain_events(), vec![Event::ImagesChanged, Event::SelectionChanged { selected: Some(images[0].id) }]);
    }

    #[test]
    fn a_failed_open_changes_nothing_and_names_only_the_file() {
        let mut e = engine_with(&["10x10.png"]);
        let before = e.state().clone();
        let r = e.execute(Command::FileOpen { paths: vec!["/secret/dir/4x4.png".into(), "/secret/dir/broken.png".into()] });
        let Err(err @ EngineError::Open { .. }) = r else { panic!("{r:?}") };
        assert!(matches!(&err, EngineError::Open { file, .. } if file == "broken.png"));
        assert!(!err.to_string().contains("/secret"));
        assert_eq!(e.state(), &before);
        assert!(e.drain_events().is_empty());
    }

    #[test]
    fn reports_never_contain_paths() {
        let mut e = engine_with(&["10x10.png"]);
        let json = serde_json::to_string(&e.execute(Command::ImageList).unwrap()).unwrap();
        assert!(!json.contains("/photos"), "{json}");
        assert!(json.contains("10x10.png"));
    }

    #[test]
    fn removing_the_selection_selects_a_neighbour() {
        let mut e = engine_with(&["1x1.png", "2x2.png", "3x3.png"]);
        let ids: Vec<_> = e.state().images.iter().map(|i| i.id).collect();
        e.execute(Command::ImageSelect { id: ids[1] }).unwrap();
        e.execute(Command::ImageRemove { id: ids[1] }).unwrap();
        assert_eq!(e.state().selected, Some(ids[2]));
        e.execute(Command::ImageRemove { id: ids[2] }).unwrap();
        assert_eq!(e.state().selected, Some(ids[0]));
        e.execute(Command::ImageRemove { id: ids[0] }).unwrap();
        assert_eq!(e.state().selected, None);
        assert!(matches!(e.execute(Command::ImageRemove { id: ids[0] }), Err(EngineError::UnknownImage(_))));
    }

    #[test]
    fn output_size_needs_a_selection_and_follows_the_request() {
        let mut e = Engine::new(Services::none().with_probe(NameProbe));
        assert_eq!(e.execute(Command::EnhanceOutputSize), Err(EngineError::NoSelection));
        e.execute(Command::FileOpen { paths: vec!["640x480.png".into()] }).unwrap();
        e.execute(Command::EnhanceSetScale { request: ScaleRequest::Width { width: 1280 } }).unwrap();
        let out = e.execute(Command::EnhanceOutputSize).unwrap();
        assert_eq!(out, Outcome::OutputSize { source: Dimensions::new(640, 480).unwrap(), target: Dimensions::new(1280, 960).unwrap() });
    }

    #[test]
    fn invalid_settings_are_refused_and_unchanged() {
        let mut e = Engine::new(Services::none());
        assert!(matches!(e.execute(Command::EnhanceSetScale { request: ScaleRequest::Factor { factor: -2.0 } }), Err(EngineError::Invalid(_))));
        assert_eq!(e.state().scale, ScaleRequest::default());
        assert!(e.drain_events().is_empty());
    }

    #[test]
    fn unchanged_settings_emit_no_event() {
        let mut e = Engine::new(Services::none());
        e.execute(Command::ViewSetComparison { mode: ComparisonMode::default() }).unwrap();
        assert!(e.drain_events().is_empty());
        e.execute(Command::ViewSetComparison { mode: ComparisonMode::SideBySide }).unwrap();
        assert_eq!(e.drain_events(), vec![Event::ViewChanged]);
    }

    #[test]
    fn models_status_is_unavailable_without_the_ai_layer() {
        let mut e = Engine::new(Services::none());
        let out = e.execute(Command::ModelsStatus).unwrap();
        assert!(matches!(out, Outcome::ModelsStatus { upscale: Availability::Unavailable { .. } }));
    }

    #[test]
    fn models_status_relays_the_shared_client() {
        let dir = std::env::temp_dir().join(format!("repixel-engine-test-{}", std::process::id()));
        let inference = repixel_inference::Inference::with_store(dir.join("connections.json")).unwrap();
        let mut e = Engine::new(Services::none().with_inference(inference));
        // An empty shared store binds nothing: the client's reason comes through unchanged.
        let Outcome::ModelsStatus { upscale: Availability::Unavailable { reason } } = e.execute(Command::ModelsStatus).unwrap() else {
            panic!("an empty store cannot be ready")
        };
        assert!(!reason.contains("not set up in this session"), "{reason}");
    }

    #[test]
    fn json_and_typed_dispatch_agree() {
        let mut a = engine_with(&["300x200.png"]);
        let mut b = engine_with(&["300x200.png"]);
        a.execute(Command::EnhanceSetScale { request: ScaleRequest::Factor { factor: 2.0 } }).unwrap();
        b.execute_json(r#"{"command":"enhance.set_scale","args":{"request":{"kind":"factor","factor":2.0}}}"#).unwrap();
        assert_eq!(a.state(), b.state());
        assert_eq!(a.execute(Command::EnhanceOutputSize).unwrap(), b.execute_json(r#"{"command":"enhance.output_size"}"#).unwrap());
    }
}
