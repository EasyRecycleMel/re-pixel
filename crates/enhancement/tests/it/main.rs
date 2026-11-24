//! The pipeline against stand-in models: tiling is exact, sizes and alpha come out as asked, and cancellation,
//! failures and an unready model are reported, never papered over.

use repixel_core::{Dimensions, ScaleRequest};
use repixel_enhancement::{EnhanceError, Picture, RunningTile, TilePoll, TileRunner, upscale};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// A model whose output pixel at `scale` is a per-channel sum, wrapped, of the input within `radius` of it, seen
/// only inside the tile it is given: too little context shows at the seams.
fn box_model(rgb: &[u8], w: u32, h: u32, radius: i64, scale: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * scale * h * scale * 3) as usize);
    for oy in 0..h * scale {
        for ox in 0..w * scale {
            let (cx, cy) = (i64::from(ox / scale), i64::from(oy / scale));
            let mut sum = [0u32; 3];
            for y in (cy - radius).max(0)..=(cy + radius).min(i64::from(h) - 1) {
                for x in (cx - radius).max(0)..=(cx + radius).min(i64::from(w) - 1) {
                    let i = ((y * i64::from(w) + x) * 3) as usize;
                    for c in 0..3 {
                        sum[c] += u32::from(rgb[i + c]);
                    }
                }
            }
            out.extend(sum.map(|s| (s % 251) as u8));
        }
    }
    out
}

struct Fake {
    radius: u32,
    scale: u32,
    max_pixels: u64,
    ready: Result<String, String>,
    fail_at: Option<u32>,
    started: AtomicU32,
    /// Polls before a tile reports done.
    polls: u32,
    sizes: Mutex<Vec<(u32, u32)>>,
}

impl Fake {
    fn new(radius: u32, scale: u32, max_edge: u64) -> Self {
        Fake {
            radius,
            scale,
            max_pixels: max_edge * max_edge,
            ready: Ok("Stand-in".into()),
            fail_at: None,
            started: AtomicU32::new(0),
            polls: 0,
            sizes: Mutex::new(Vec::new()),
        }
    }
}

struct FakeTile {
    out: Option<(Vec<u8>, u32, u32)>,
    polls: u32,
    failed: bool,
}

impl RunningTile for FakeTile {
    fn poll(&mut self) -> TilePoll {
        if self.failed {
            return TilePoll::Failed("the stand-in failed".into());
        }
        if self.polls > 0 {
            self.polls -= 1;
            return TilePoll::Running(None);
        }
        match self.out.take() {
            Some((rgb, width, height)) => TilePoll::Done { rgb, width, height },
            None => TilePoll::Failed("polled after done".into()),
        }
    }

    fn cancel(&self) {}
}

impl TileRunner for Fake {
    fn ready(&self) -> Result<String, String> {
        self.ready.clone()
    }

    fn context(&self) -> u32 {
        self.radius
    }

    fn max_tile_pixels(&self) -> u64 {
        self.max_pixels
    }

    fn start(&self, rgb: Vec<u8>, w: u32, h: u32) -> Result<Box<dyn RunningTile>, String> {
        let n = self.started.fetch_add(1, Ordering::SeqCst);
        self.sizes.lock().unwrap().push((w, h));
        let out = box_model(&rgb, w, h, i64::from(self.radius), self.scale);
        Ok(Box::new(FakeTile { out: Some((out, w * self.scale, h * self.scale)), polls: self.polls, failed: self.fail_at == Some(n) }))
    }
}

fn rgba(w: u32, h: u32, alpha: impl Fn(u32, u32) -> u8) -> Vec<u8> {
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            px.extend([(i.wrapping_mul(2_654_435_761) >> 24) as u8, (x * 7) as u8, (y * 11) as u8, alpha(x, y)]);
        }
    }
    px
}

fn rgb_of(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect()
}

fn run(fake: &Fake, w: u32, h: u32, px: &[u8], request: ScaleRequest) -> Result<repixel_enhancement::Enhanced, EnhanceError> {
    let picture = Picture { dimensions: Dimensions::new(w, h).unwrap(), rgba: px };
    upscale(fake, picture, request, &AtomicBool::new(false), &mut |_, _| {})
}

#[test]
fn a_tiled_run_is_the_whole_picture_run() {
    // Tiles of at most 20 × 20 with 2 pixels of context: 16-pixel cores, so a 70 × 45 picture takes 15 tiles.
    let fake = Fake::new(2, 4, 20);
    let (w, h) = (70, 45);
    let px = rgba(w, h, |_, _| 255);
    let out = run(&fake, w, h, &px, ScaleRequest::Factor { factor: 4.0 }).unwrap();
    assert!(out.tiles > 1, "the picture was tiled");
    assert!(fake.sizes.lock().unwrap().iter().all(|&(tw, th)| u64::from(tw) * u64::from(th) <= fake.max_pixels), "every tile fits the model");
    let whole = box_model(&rgb_of(&px), w, h, 2, 4);
    assert_eq!(rgb_of(&out.rgba), whole);
    assert!(out.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255), "an opaque picture stays opaque");
}

#[test]
fn the_size_asked_for_is_the_size_made_and_alpha_follows_the_source() {
    let fake = Fake::new(1, 4, 64);
    let (w, h) = (40, 30);
    // Transparent on the left half, opaque on the right.
    let px = rgba(w, h, |x, _| if x < w / 2 { 0 } else { 255 });
    let out = run(&fake, w, h, &px, ScaleRequest::Width { width: 100 }).unwrap();
    assert_eq!(out.dimensions, Dimensions::new(100, 75).unwrap());
    assert_eq!(out.rgba.len(), 100 * 75 * 4);
    let alpha_at = |x: usize, y: usize| out.rgba[(y * 100 + x) * 4 + 3];
    assert!(alpha_at(5, 40) < 16 && alpha_at(95, 40) > 240, "left stays clear, right stays solid");
}

#[test]
fn cancelling_stops_before_the_next_tile() {
    let fake = Fake::new(2, 4, 20);
    let (w, h) = (70, 45);
    let px = rgba(w, h, |_, _| 255);
    let cancel = AtomicBool::new(false);
    let picture = Picture { dimensions: Dimensions::new(w, h).unwrap(), rgba: &px };
    let mut seen = Vec::new();
    let result = upscale(&fake, picture, ScaleRequest::default(), &cancel, &mut |done, total| {
        seen.push((done, total));
        if done == 1 {
            cancel.store(true, Ordering::Release);
        }
    });
    assert_eq!(result, Err(EnhanceError::Cancelled));
    assert_eq!(fake.started.load(Ordering::SeqCst), 1, "no tile starts after the cancel");
    assert!(seen.last().is_some_and(|&(done, total)| done < total));
}

#[test]
fn an_unready_model_and_a_failing_one_are_reported() {
    let px = rgba(8, 8, |_, _| 255);
    let unready = Fake { ready: Err("No model is installed.".into()), ..Fake::new(1, 4, 64) };
    assert_eq!(run(&unready, 8, 8, &px, ScaleRequest::default()), Err(EnhanceError::NotReady("No model is installed.".into())));
    assert_eq!(unready.started.load(Ordering::SeqCst), 0);
    let failing = Fake { fail_at: Some(0), ..Fake::new(1, 4, 64) };
    assert!(matches!(run(&failing, 8, 8, &px, ScaleRequest::default()), Err(EnhanceError::Model(_))));
}

#[test]
fn pixels_that_do_not_match_the_size_are_refused() {
    let fake = Fake::new(1, 4, 64);
    let picture = Picture { dimensions: Dimensions::new(8, 8).unwrap(), rgba: &[0; 10] };
    assert!(matches!(upscale(&fake, picture, ScaleRequest::default(), &AtomicBool::new(false), &mut |_, _| {}), Err(EnhanceError::Invalid(_))));
}
