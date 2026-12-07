# Video upscaling (plan)

Status: accepted, 2026-12-06: decisions 1 and 2 are taken and video is phase 9 of the [roadmap](../../ROADMAP.md).
No step is done. The video side's interface is built first, with upscaling marked as coming soon; the models and
writing videos follow (see Steps).

RePixel enlarges pictures. This plan adds videos to the same app: a person opens one or more clips, or a folder of
them, previews a few seconds, and RePixel writes an enlarged copy of each with the sound kept. Videos reuse what
pictures already have (the engine, the models and their downloads, tiling, the job queue, the command line), so they
belong in RePixel rather than in a second app.

## What the shared libraries give

Everything below is clean-room, pure Rust in storytold/craft-libs at the pinned revision, so RePixel adds no C code
and no `unsafe`. None of it has been measured on real clips yet; step 2 does that.

- **Video codecs** (`craft-video`, one feature per codec):
  - H.264: decoder for Baseline, Main and High, progressive 8-bit 4:2:0 only; encoder for Constrained Baseline, Main
    and High.
  - HEVC: decoder and encoder for Main and Main 10.
  - VP9 and AV1: decoders and encoders.
  - ProRes 422 and 4444: decoder (with interlaced frames) and encoder.
  - Others: MPEG-2 (decoder and encoder), MPEG-1 (decoder), DNxHD/HR, FFV1, VP8, Motion JPEG and more.
  - `TrackDecoder` picks the decoder for a track and returns codec-neutral `VideoFrame`s; decoders hold pictures
    within a memory budget.
- **Containers** (`craft-media`): MP4 and MOV, Matroska and WebM, MPEG transport streams and MXF (read and write);
  AVI and Ogg (read).
- **Sound** (`craft-audio`): AAC, ALAC, Opus, MP3, AC-3 and more. RePixel only needs to copy the sound's packets into
  the new file unchanged, which the containers alone do.

Gaps already visible: interlaced H.264 (old camcorder and broadcast footage) and 10-bit or 4:2:2 H.264 do not
decode.

## What video needs that pictures do not

### Time

The General model takes about 4 µs per source pixel on an Apple M4 (the image path, end to end). Applied to every
frame of one minute at 30 frames a second (1800 frames):

| Source | Pixels per frame | Per frame | One minute |
|---|---|---|---|
| 480p (854 × 480) | 0.41 M | about 1.6 s | about 50 min |
| 720p (1280 × 720) | 0.92 M | about 3.7 s | about 1.8 h |
| 1080p (1920 × 1080) | 2.07 M | about 8.3 s | about 4.1 h |

So video upscaling is long work, and it is worth the most on small, old sources, which are also the quickest. The
interface has to make that bearable:

- **a preview** of a few seconds before committing;
- **trimming** to the part that matters;
- **an honest estimate** before running, for each video and for all the videos checked (a batch adds the hours
  up), and the time left while running;
- **resuming** after a quit or a crash, from the last finished stretch;
- **sustained heat**: a fanless Mac slows down over hours (step 1 of the Fine detail plan measured twelve tiles; video
  runs for hours).

Fine detail is out: about 40 s per 1024-pixel square makes a single second of 1080p video take hours.

### Flicker

Each model enlarges one picture at a time. Run on frames one by one, the detail it adds differs slightly from frame
to frame, and textures shimmer. Three ways to handle it, to be measured in step 6:

1. **Per frame only**, the flicker disclosed. Quickest to ship; worst on grain, foliage and faces.
2. **A cheap steadying step**: where a region of the source hardly changed between two frames, keep more of the
   previous result there. Cheap, but it can leave trails on fast motion.
3. **A model that looks at neighbouring frames.** The best results, but a new runner, more memory, and each
   candidate's licence checked under [model-licensing.md](../model-licensing.md) before anything is downloaded.

The Art model was published for animated video and may flicker least on drawn content; step 6 measures it.

### Colour

Video stores luma and chroma (YCbCr) with a matrix (BT.601, BT.709 or BT.2020), a range (limited or full) and a
transfer (SDR, or HDR as PQ or HLG). The models take RGB. Every frame is converted in and back with the clip's own
tags, and the output keeps them. Recent iPhones record HDR video by default (10-bit HEVC, HLG-compatible), so HDR
clips are common (decision 6).

### Output

- **Codec and container**: decision 3. The frame rate, the timestamps (phones record variable frame rates) and the
  sound are kept as they are.
- **Size**: 4× of 1080p is 8K, which many players and encoders handle badly. The default is decision 7.
- **Disk**: the output, plus the stretches already finished while it runs.

### Memory

Frames are streamed: decoded, enlarged and encoded a few at a time, never the whole clip in memory. The decoders'
budget bounds what they hold.

## How it fits RePixel

- **One app.** The same engine, models, store, settings and command line; one download and one release.
- **The file decides.** Opening or dropping videos opens the video workspace; pictures open the picture workspace.
  Opening files from Finder or dropping them on the Dock icon needs no extra choice. A folder or a drop that holds
  both kinds adds each file to its own side.
- **The empty window offers both.** "Open an image to begin" becomes two large choices, "Upscale images" and
  "Upscale a video", with one button each (Open Images…, Open Videos…). It goes away once something is open.
- **One Open button per kind.** Its Open window takes files or a folder. The Mac's Open window can do both at once,
  and rfd, under the shared dialog crate, offers it there (`pick_files_or_folders`, macOS only); craft-libs'
  `PickKind` has no such kind yet, so that is added upstream first (shared rule 9). The Open windows of Windows and
  Linux pick either files or a folder; there the button opens files. File › Open Folder… stays in the menu, and
  drops take folders, everywhere. The picture side changes the same way: the bar's folder button goes.
- **A switch at the top** ("Images" | "Video") moves between the two and remembers the last one.
- **The video workspace** (batches as pictures have them):
  - the viewport shows one frame of the selected video, with the comparison views pictures have (Original,
    Enhanced, Split, Side by Side) on that frame;
  - a timeline under it, for the selected video, with in and out points for trimming, and frame steps by keyboard;
  - the video list at the foot, as the image list: Open Videos… in the bar above it, and per row a
    check box, the name, length, range, sizes, model, time and status; each video keeps its own range and
    settings;
  - **Preview** enlarges a few seconds around the current frame, to judge the model and the flicker before the long
    run;
  - the side panel holds the model, the size, the output (codec, quality) and the sound for the selected video,
    the time for it and for all the checked videos, and Upscale;
  - running goes through the checked videos one after another and shows frames done, the time left, Pause and
    Cancel; a run that was stopped offers to pick up where it left off.
- **Names** are plain words of our own (standards/naming.md); none is a vendor's product or feature name.
- **Access**: the timeline is a slider whose value reads as a time; frame steps and in and out points work by
  keyboard; progress is announced in a live region, as for pictures.

## Design

### `repixel-video-io` (L1, new crate)

- Opens a clip through `craft-media` and `craft-video`: its tracks, length, frame rate, size, colour tags and sound.
- Reads frames as RGB, converted with the clip's own matrix, range and transfer; seeks to a frame (the nearest key
  frame, then decodes forward).
- Writes a clip: frames back to YCbCr with the source's tags, encoded and muxed, the sound's packets copied
  unchanged.
- Bounds: the size, length and memory limits a hostile file could push, with its inputs in the crate's hostile-input
  sweep.

### Enhancement and the temporal step

- Each frame goes through the picture pipeline (`repixel-enhancement`: tiles, the model runners, resampling to the
  size asked for), so every model and runner works for video without a copy.
- The steadying step or the neighbouring-frame model (step 6's choice) sits between the frames and the encoder, in
  `repixel-enhancement` or a crate of its own.

### Engine, command line and automation

- Video state in the engine next to the images: the open videos, each with its range and output choices, the
  selection and the run.
- Commands (each registered only once it works): `video.open` (all-or-nothing, as `file.open`),
  `video.open_folder` (opens what it can, reports the rest), `video.select`, `video.remove`, `video.set_range`,
  `video.set_output`, `video.estimate`, `video.preview`, `video.run` (the checked videos, one after another),
  `video.pause`, `video.resume`, `video.cancel`.
- A run writes the output in stretches of a few seconds, each starting on a key frame, into a work folder next to
  the output. Resuming starts at the first unfinished stretch; the last step joins them into the final file. Nothing
  is written over an existing file, as with pictures.
- `repixel-cli video upscale <file or folder>... --model <id> --scale N --from T --to T --codec <id> --out <folder>`
  (`--from` and `--to` for a single file), and `repixel-cli video estimate`. Automation gets the same commands.

### Interface

- The start screen's two choices and the Images | Video switch.
- The video list, built like the image list (the framework's `Table`), and its bar.
- The video workspace above, built from the framework's canvas, slider and panel widgets; colours, sizes and fonts
  from theme tokens.

## Steps

Each step is one pull request. The owner's order (2026-12-06): the whole video side as designed first, working for
real but without upscaling, which it marks as coming soon; then the models and writing videos.

1. **Roadmap and order**: video is phase 9; this order.
2. **`repixel-video-io`**: open a clip (MP4 and MOV, Matroska and WebM) through `craft-media`; its facts (length, size,
   frame rate, codec, colour tags, sound); frames decoded through `craft-video` and converted to RGB with the clip's
   own matrix, range and transfer; seeking. Tests on small clips of our own (made for the purpose, their
   provenance recorded), and the decoded frames compared with the Mac's own decoder (a small script over
   AVFoundation) for H.264, HEVC and a phone's HDR clip.
3. **Engine and command line**: the video state (a list of videos, each with its range; the selected one; which side
   shows), and the commands that work without a model: `video.open`, `video.open_folder`, `video.select`,
   `video.remove`, `video.set_range`, and switching sides; `repixel-cli video info`.
4. **Interface**: the Images | Video switch, the empty window's two choices, and the video workspace: the frame
   viewer (Original; the other views once results exist), the timeline (scrubbing, frame steps, in and out points
   by keyboard too), the video list, and the side panel with the video's facts and size. The model section and
   the Upscale button say that video upscaling is coming soon (shared rule 15: nothing pretends to work).
5. **One Open window for files or a folder**: added to craft-libs first, then one Open button per kind, on the
   picture side too.
6. **Models on video**: the General and Art models' time per frame at 480p, 720p and 1080p; flicker on a still and
   a panning shot, and the three ways above compared (decision 4); the Kandinsky video model the owner asked for,
   once its licence is checked.
7. **Writing videos and running**: frames back to YCbCr with the source's tags, encoded and muxed, the sound copied
   (decisions 3 and 6); runs in stretches with resume, one video after another; the estimate and the preview;
   Upscale turned on.
8. **Documents**: which models are offered for video, the hardware numbers, the parity checklist, release notes.

## Risks

- **Speed.** Hours for a few minutes of 1080p, and a batch adds them up. The preview, trimming, the estimate (per
  video and in total) and resume are what make it usable.
- **The shared codecs on real files.** Phone, camera and screen-recorder files exercise corners the libraries may not
  have met. Step 2 finds out before anything else is built on them; problems are fixed upstream in craft-libs (shared
  rule 9), not patched in RePixel.
- **Flicker.** If no way is good enough, the first version ships per-frame results with the flicker disclosed.
- **Colour.** A wrong matrix or range shifts every colour slightly; HDR handled as SDR looks washed out. Each frame's
  conversion is tested both ways.
- **Encoder licensing.** H.264 and HEVC are covered by patent pools; AV1 and VP9 were published royalty-free. Which
  encoders a free app ships is decision 3.
- **Disk and heat** over long runs, as above.

## Decisions for the repository owner

1. **Video in RePixel, and the roadmap.** Decided on 2026-12-06: **one app**, and **video is roadmap phase 9**,
   no longer out of scope. Built in the order under Steps: the interface first, upscaling marked as coming soon.
2. **How the app opens and the video workspace.** Decided on 2026-12-06, from a mock-up the owner approved: **the
   file decides, the empty window offers both with one Open button each, and an Images | Video switch at the
   top**, not a window that asks at every start. The video workspace is as described under "How it fits
   RePixel": one frame with the comparison views, a timeline under it, the video list at the foot, and the side
   panel with the time for the selected video and for all checked ones.
3. **Output codecs.** Recommended: H.264 in MP4 by default (plays everywhere), HEVC for smaller files, ProRes for
   editing, AV1 later. To be weighed against the encoder licensing above before release.
4. **Flicker for the first version.** Per frame with the flicker disclosed, the steadying step, or wait for a
   neighbouring-frame model. Decided after step 6's measurements.
5. **Models offered for video.** Recommended: General and Art (the fastest), the Photo models with their time shown,
   never Fine detail. The owner also wants a video model from the Kandinsky family, the publishers of Fine detail's
   model; which one, and its licence under [model-licensing.md](../model-licensing.md), is checked in step 6.
6. **HDR clips.** Keep HDR (10-bit out, tags kept), convert to SDR, or refuse with a clear message in the first
   version. Recommended: keep HDR, since phones record it by default; decided after step 2 shows the 10-bit path.
7. **Default output size.** Recommended: 2×, capped at 4K (3840 × 2160), with 4× and other sizes on request.
