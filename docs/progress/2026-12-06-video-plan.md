# 2026-12-06 — A plan for video upscaling

The owner asked whether videos belong in RePixel or in a separate app, and whether the app should ask "images or
video?" when it starts. [design/video.md](../design/video.md) is the plan: one app; the opened file decides the
workspace, the empty window offers both, and a switch at the top moves between them. After seeing a mock-up, the
owner asked that videos batch as pictures do (a video list, run one video after another) and for one Open button
per kind, whose Open window takes files or a folder (on macOS; it needs a new pick kind in craft-libs). The owner
then approved the mock-up's layout: decision 2 is taken, and with it the one-app half of decision 1.

## Changed

- New plan, [design/video.md](../design/video.md): what the shared Craft libraries give (pure-Rust decoders and
  encoders for H.264, HEVC, VP9, AV1 and ProRes, MP4/MOV/MKV reading and writing, sound), what video needs that
  pictures do not (time, flicker, colour, output, memory), the design (`repixel-video-io`, runs in stretches with
  resume, a video list run one after another, `video.*` commands, `repixel-cli video`), six steps and seven
  decisions for the owner.
- The roadmap points to it; video stays out of scope until decision 1.

## Checked

- The codec, container and sound support against the module documentation of craft-libs at the pinned revision.
- The time table from the General model's measured 4 µs per source pixel on an Apple M4 (the image path); step 1
  measures frames for real.

## Not done

- Nothing is built. Decisions 3 to 7 and the roadmap phase are still open; step 1 (measurements) can start.
