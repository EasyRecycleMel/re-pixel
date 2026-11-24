//! One tile through the shared client: the pixels go out as an inline PNG, the model's PNG comes back.

use craft::image_codecs::{self as codecs, ChannelLayout, EncodeOptions, Format, Image, PngCompression, SampleType};
use craft_ai_client::Job;
use craft_ai_core::{Event, JobState, Payload};

/// Encodes `w × h` RGB8 pixels as a PNG for a request.
pub(crate) fn encode_rgb(rgb: Vec<u8>, w: u32, h: u32) -> Result<Vec<u8>, String> {
    let image = Image::from_u8(w, h, ChannelLayout::Rgb, rgb).map_err(|e| e.to_string())?;
    let options = EncodeOptions { png_compression: PngCompression::Fast, ..EncodeOptions::default() };
    codecs::encode(&image, Format::Png, &options).map_err(|e| e.to_string())
}

/// Where a tile job stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TilePoll {
    /// Still running; the runner's percentage when it reports one.
    Running(Option<u8>),
    /// Done: the model's RGB8 output and its size.
    Done { rgb: Vec<u8>, width: u32, height: u32 },
    /// It failed, in words a person can read.
    Failed(String),
    /// It was cancelled.
    Cancelled,
}

/// A tile started on the shared client.
pub struct TileJob {
    job: Job,
    /// The last output seen: the client hands events out once, so they are kept across polls.
    output: Option<Vec<u8>>,
}

impl TileJob {
    pub(crate) fn new(job: Job) -> Self {
        TileJob { job, output: None }
    }

    /// The job's state now.
    pub fn poll(&mut self) -> TilePoll {
        let snapshot = match self.job.poll() {
            Ok(s) => s,
            // A retryable error says nothing about the job (the local engine never returns one); poll again.
            Err(e) if e.is_retryable() => return TilePoll::Running(None),
            Err(e) => return TilePoll::Failed(e.to_string()),
        };
        for event in snapshot.events {
            if let Event::Output(output) = event
                && let Payload::Inline { data, .. } = output.payload
            {
                self.output = Some(data);
            }
        }
        match snapshot.state {
            JobState::Queued => TilePoll::Running(None),
            JobState::Running { percent } => TilePoll::Running(percent),
            JobState::Succeeded => match self.output.take() {
                Some(png) => decode_rgb(&png),
                None => TilePoll::Failed("The model finished without a picture.".to_owned()),
            },
            JobState::Failed { error } => TilePoll::Failed(error.to_string()),
            JobState::Cancelled => TilePoll::Cancelled,
        }
    }

    /// Asks the job to stop. Stopping is cooperative: poll until it reports `Cancelled` (or finished first).
    pub fn cancel(&self) {
        let _ = self.job.cancel();
    }
}

fn decode_rgb(png: &[u8]) -> TilePoll {
    match codecs::decode(png) {
        Ok(image) => {
            let (width, height) = image.dimensions();
            let rgb = image.convert(ChannelLayout::Rgb, SampleType::U8).into_data();
            TilePoll::Done { rgb, width, height }
        }
        Err(e) => TilePoll::Failed(format!("The model's picture could not be read: {e}")),
    }
}
