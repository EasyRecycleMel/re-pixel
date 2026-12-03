//! Background decoding for the viewport and the queue.
//!
//! Decoding runs on the framework's job queue, never on the UI thread. The selected image is decoded at full
//! size (visible priority) and kept; every other queued image is decoded once for its thumbnail (background
//! priority) and its pixels dropped, so memory follows one image, not the whole queue. Jobs for an image that
//! is no longer wanted are cancelled.

use craft::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use craft::host::queue::{JobQueue, Priority, QueueOptions};
use craft::host::{Jobs, Wake};
use repixel_core::{ImageId, Orientation, Straighten};
use repixel_engine::State;
use repixel_image_io::{DisplayImage, ImportLimits, load_display, thumbnail};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

/// The longest edge of a queue thumbnail, in pixels.
const THUMB_EDGE: u32 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Want {
    /// Full size for the viewport, with a thumbnail made on the way.
    Full,
    /// The thumbnail only.
    Thumb,
}

type Key = (ImageId, Want);

struct Decoded {
    full: Option<Arc<DisplayImage>>,
    thumb: DisplayImage,
}

/// The selected image's pixels, with a revision the viewport keys its textures by: as decoded, and turned as the
/// image's orientation says.
pub(crate) struct Shown {
    pub id: ImageId,
    /// The picture turned as `orientation` says: what the viewport shows.
    pub image: Arc<DisplayImage>,
    pub revision: u64,
    pub orientation: Orientation,
    /// The picture as decoded, for a result made at another orientation.
    pub raw: Arc<DisplayImage>,
    pub raw_revision: u64,
}

/// A queue thumbnail: its pixels as decoded, and its texture turned and levelled as `turned` says.
struct Thumb {
    pixels: DisplayImage,
    texture: TextureHandle,
    turned: (Orientation, Straighten),
}

/// Decoded pictures for the window.
pub(crate) struct Loader {
    queue: JobQueue<Key, Result<Decoded, String>>,
    limits: ImportLimits,
    shown: Option<Shown>,
    thumbs: HashMap<ImageId, Thumb>,
    asked: HashSet<Key>,
    errors: HashMap<ImageId, String>,
    next_revision: u64,
}

impl Loader {
    pub(crate) fn new(jobs: Arc<dyn Jobs>, wake: Wake) -> Self {
        let queue = JobQueue::new(jobs, wake, QueueOptions { lanes: 2, name: "repixel-decode" });
        Loader { queue, limits: ImportLimits::default(), shown: None, thumbs: HashMap::new(), asked: HashSet::new(), errors: HashMap::new(), next_revision: 0 }
    }

    /// Takes finished decodes, drops what the queue no longer holds, and asks for what is missing. Once per pass.
    pub(crate) fn update(&mut self, ctx: &Context, state: &State) {
        while let Some(done) = self.queue.try_recv() {
            let (id, want) = done.key;
            self.asked.remove(&(id, want));
            if state.image(id).is_none() {
                continue;
            }
            match done.result {
                Ok(decoded) => {
                    self.thumbs.entry(id).or_insert_with(|| Thumb {
                        texture: texture(ctx, id, &decoded.thumb),
                        pixels: decoded.thumb,
                        turned: (Orientation::default(), Straighten::default()),
                    });
                    if let Some(full) = decoded.full
                        && state.selected == Some(id)
                    {
                        let raw_revision = self.revision();
                        let revision = self.revision();
                        self.shown = Some(Shown { id, image: full.clone(), revision, orientation: Orientation::default(), raw: full, raw_revision });
                    }
                }
                Err(e) => {
                    self.errors.insert(id, e);
                }
            }
        }
        self.forget_removed(state);
        self.turn(ctx, state);
        self.ask(state);
    }

    /// A fresh revision.
    fn revision(&mut self) -> u64 {
        self.next_revision += 1;
        self.next_revision
    }

    /// Turns the shown picture whose image's orientation changed, and turns and levels the thumbnails whose image's
    /// orientation or straightening changed (the viewport draws the shown picture levelled itself).
    fn turn(&mut self, ctx: &Context, state: &State) {
        for (id, thumb) in &mut self.thumbs {
            let Some(wanted) = state.image(*id).map(|i| (i.orientation, i.straighten)).filter(|w| *w != thumb.turned) else { continue };
            if let Some(turned) = thumb.pixels.oriented(wanted.0).and_then(|t| t.straightened(wanted.1)) {
                thumb.texture = texture(ctx, *id, &turned);
                thumb.turned = wanted;
            }
        }
        let wanted = self.shown.as_ref().and_then(|s| state.image(s.id).map(|i| i.orientation).filter(|o| *o != s.orientation));
        if let Some(orientation) = wanted {
            let revision = self.revision();
            if let Some(shown) = self.shown.as_mut()
                && let Some(turned) = shown.raw.oriented(orientation)
            {
                shown.image = Arc::new(turned);
                shown.orientation = orientation;
                shown.revision = revision;
            }
        }
    }

    fn forget_removed(&mut self, state: &State) {
        self.thumbs.retain(|id, _| state.image(*id).is_some());
        self.errors.retain(|id, _| state.image(*id).is_some());
        if self.shown.as_ref().is_some_and(|s| state.selected != Some(s.id)) {
            self.shown = None;
        }
        let selected = state.selected;
        // A full decode of an image that is no longer selected is not needed any more.
        let cancelled = self.queue.reprioritize(|&(id, want), p| match want {
            Want::Full if Some(id) != selected => None,
            _ if state.image(id).is_none() => None,
            _ => Some(p),
        });
        for key in cancelled {
            self.asked.remove(&key);
        }
    }

    fn ask(&mut self, state: &State) {
        if let Some(selected) = state.selected_image()
            && self.shown.as_ref().is_none_or(|s| s.id != selected.id)
            && !self.errors.contains_key(&selected.id)
        {
            self.submit(selected.id, Want::Full, selected.path.clone(), Priority::VISIBLE);
        }
        for image in &state.images {
            if !self.thumbs.contains_key(&image.id) && !self.errors.contains_key(&image.id) && !self.asked.contains(&(image.id, Want::Full)) {
                self.submit(image.id, Want::Thumb, image.path.clone(), Priority::BACKGROUND);
            }
        }
    }

    fn submit(&mut self, id: ImageId, want: Want, path: PathBuf, priority: Priority) {
        if !self.asked.insert((id, want)) {
            return;
        }
        let limits = self.limits;
        self.queue.submit((id, want), priority, move |cancel| {
            let image = load_display(&path, &limits).map_err(|e| e.to_string())?;
            if cancel.is_cancelled() {
                return Err("cancelled".to_owned());
            }
            let thumb = thumbnail(&image, THUMB_EDGE);
            let full = (want == Want::Full).then(|| Arc::new(image));
            Ok(Decoded { full, thumb })
        });
    }

    /// The selected image's pixels, once decoded.
    pub(crate) fn shown(&self, id: ImageId) -> Option<&Shown> {
        self.shown.as_ref().filter(|s| s.id == id)
    }

    /// An image's thumbnail texture, once decoded.
    pub(crate) fn thumb(&self, id: ImageId) -> Option<&TextureHandle> {
        self.thumbs.get(&id).map(|t| &t.texture)
    }

    /// Why an image could not be decoded.
    pub(crate) fn error(&self, id: ImageId) -> Option<&str> {
        self.errors.get(&id).map(String::as_str)
    }
}

fn texture(ctx: &Context, id: ImageId, image: &DisplayImage) -> TextureHandle {
    let size = [image.dimensions.width() as usize, image.dimensions.height() as usize];
    ctx.load_texture(format!("repixel-thumb-{id}"), ColorImage::from_rgba_unmultiplied(size, &image.rgba), TextureOptions::LINEAR)
}
