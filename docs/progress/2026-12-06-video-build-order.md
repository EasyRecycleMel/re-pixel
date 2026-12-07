# 2026-12-06 — Video on the roadmap, and the order to build it

The owner approved the video side's design and asked to build it now: the whole video side as designed, with
upscaling marked as coming soon until the video models come, one of them from the Kandinsky family.

## Changed

- [ROADMAP.md](../../ROADMAP.md): video is phase 9 and no longer out of scope for the first release.
- [design/video.md](../design/video.md): accepted; decision 1 taken (one app, roadmap phase 9); the steps reordered:
  the video file crate, the engine and command line, and the interface first, working for real without
  upscaling, which they mark as coming soon; then one Open window for files or a folder (craft-libs first), the
  models on video (time, flicker, the Kandinsky video model once its licence is checked), writing videos and
  running, and the documents.

## Not done

- Nothing is built yet; step 2 (`repixel-video-io`) is next.
