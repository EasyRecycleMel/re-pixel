# Model support

**No model is supported for release yet.** One model runs for development (`realesr-general-x4v3`, see
[model-licensing.md](model-licensing.md)); until a model is installed RePixel reports AI upscaling as unavailable,
with the shared client's reason.

A model is supported only when every item below is true and recorded here:

1. Its code and weight licences are reviewed and allowed ([model-licensing.md](model-licensing.md)).
2. Its weights come from the upstream publisher (or a documented conversion of them), pinned by revision and
   SHA-256, in a non-executable format (no Python pickles at run time).
3. It runs through a Craft AI engine runner, on CPU at least.
4. Its input and output contract is documented: tensor shapes, channel order, value range and normalisation,
   colour encoding (gamma sRGB or linear), native scale, padding needs, precision.
5. Its output is validated against the upstream implementation on fixed inputs (largest difference recorded),
   and tiled output against untiled output where both fit.
6. Its behaviour on each claimed hardware backend is measured, and a CPU fallback is disclosed as such.
7. Cancellation and failure behaviour are known and tested.

| Preset | Model | Native scale | Status |
|---|---|---|---|
| Fast | `realesr-general-x4v3` (SRVGGNetCompact) | 4× | **runs, development only** (items 2–7 hold; item 1, the weights decision, is pending) |
| Standard | `RealESRGAN_x4plus` (RRDBNet) | 4× | candidate after the first model |
| Natural | `RealESRGAN_x2plus` (RRDBNet) | 2× | candidate after the first model |
| Illustration | `RealESRGAN_x4plus_anime_6B` (RRDBNet, 6 blocks) | 4× | candidate after the first model |

Preset names are RePixel's own descriptive words; checkpoints differ in architecture and are added one at a time.

## `realesr-general-x4v3` on the checklist

1. Licence: code BSD-3-Clause; weights not separately licensed; **decision pending** (development only).
2. Weights: the publisher's release v0.2.5.0 `.pth`, SHA-256 recorded; converted to safetensors on install without
   executing the pickle (no pickle is read at run time).
3. Runners: `repixel-upscale-burn` (graphics card) and `repixel-upscale-candle` (processor), both on the
   `craft-ai-engine` `ModelRunner` contract, registered with the shared client and passing the shared runner
   conformance suite (`check_runner_paced`). The Burn runner matches the Candle runner within 1/255.
4. Contract: input RGB8 sRGB-encoded (gamma, not linear) scaled to 0..1, NCHW `[1, 3, H, W]`; 34 3×3 convolutions
   (64 features) with per-channel PReLU, pixel shuffle ×4, plus the nearest-neighbour enlarged input; output
   clamped to 0..1 and rounded to RGB8; native scale 4; no padding needs beyond the convolutions' own zero padding
   (receptive radius 34 px); float32. One request is one tile of at most 1 048 576 pixels; alpha is not seen by the
   model (the pipeline enlarges it from the source).
5. Validation: against an independent ONNX export run by rten, largest difference 1/255; tiled against untiled
   0/255 (see [model-licensing.md](model-licensing.md)).
6. Hardware: on macOS the graphics card through Burn (Metal shaders; measured on an Apple M4), else Candle with the
   Metal GPU and the processor sharing each tile, else the processor (measured on macOS: within 1/255 of
   Metal). See [hardware-support.md](hardware-support.md).
7. Cancellation stops before the next tile and cancels the running tile's job; failures (unreadable file, wrong
   network, a tile the model refuses) are reported, never replaced by a conventional resize. Tested in the
   engine, the pipeline and the window tests.
