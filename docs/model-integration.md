# Model integration

How the first real model reaches RePixel, given what exists upstream on 2026-11-24
([dependency-compatibility.md](dependency-compatibility.md)).

## What exists

- **craft-ai-integrations**: the client, roles, consent, jobs, the shared store, three engines (rten, Burn,
  Candle) and their runner contract (`ModelRunner`/`LoadedModel` in `craft-ai-engine`). The capability id
  `image.upscale` is reserved. No runner upscales; every built-in runner returns a greyscale mask.
- **LightCraft** ([storytold/lightcraft#3493](https://github.com/storytold/lightcraft/pull/3493), open, conflicting
  with `main` on 2026-11-10): a pure-Rust ONNX reader and CPU/wgpu runners that run `realesr-general-x4v3`
  (SRVGGNetCompact), tiled upscaling with a model scale and a result scale, a model manifest with SHA-256 and a
  self-test. Stacked on [storytold/lightcraft#3279](https://github.com/storytold/lightcraft/pull/3279) (AI denoise
  for finished pictures). Measured: CPU bit-identical to onnxruntime on a 16×16 tile; GPU within 3e-6 of CPU;
  256-px tile 0.28 s GPU / 2.9 s CPU on an Apple M2; 1200×900 → 2400×1800 in 11.5 s at 322 MB peak.
- Related open requests: [storytold/lightcraft#2438](https://github.com/storytold/lightcraft/issues/2438),
  [storytold/photocraft#2942](https://github.com/storytold/photocraft/issues/2942) (PhotoCraft's
  [#10780](https://github.com/storytold/photocraft/issues/10780) was closed as its duplicate),
  [storytold/photocraft#6066](https://github.com/storytold/photocraft/issues/6066),
  [storytold/photocraft#8755](https://github.com/storytold/photocraft/issues/8755).

## The path RePixel proposes

The shared rules say an app must not depend on another app's crates and that reusable code belongs upstream. So
RePixel does not copy LightCraft's runtime and does not write a third ONNX interpreter. The proposed order:

1. **Upstream the runner, not into RePixel.** An `image.upscale` runner in craft-ai-integrations for
   `realesr-general-x4v3`, on whichever path the maintainers prefer:
   - (a) a `craft-ai-engine-rten` runner: rten already reads ONNX files unmodified; operator coverage for this
     graph (`Conv`, `PRelu`, `DepthToSpace`, `Resize`, `Add`, `Clip`) has to be verified; or
   - (b) LightCraft's ONNX reader and runners extracted into a shared crate, then wrapped as an engine.
   Both need an RGB image output path in the engine (`Output` with an image payload larger than the 32 MiB inline
   limit, so `Payload::handle`).
2. **A catalogue entry** (`ai-features/src/catalogue/`): a `Feature` with capability `image.upscale`, a
   `NativeRoute` and a `ModelFile` with source, SHA-256, size and licence, once the licence decision in
   [model-licensing.md](model-licensing.md) is made. LightCraft's pinned Hugging Face export of
   `realesr-general-x4v3` (revision `488e5dda`) is the obvious candidate.
3. **Tiling** as a shared helper (rten's crate-private `matte/plane.rs` and LightCraft's `upscale_rgb` already do
   overlapped tiling), so each image-to-image runner does not re-implement it.
4. **RePixel** then turns on the engine feature of `craft-ai-client`, registers nothing of its own, and builds the
   job, preview and batch workflow on top (`repixel-enhancement`, `repixel-jobs`).

None of this has been posted upstream yet. Drafts of the issues (the model proposal, oversized results, shared
tiling) and of a comment on storytold/lightcraft#3493 are in [upstream/](upstream/README.md); posting them is the
repository owner's decision.

## Until then

RePixel's interface and CLI report AI upscaling as unavailable, with the shared client's own reason. No control
pretends to enhance, and no conventional resize is presented as AI output.
