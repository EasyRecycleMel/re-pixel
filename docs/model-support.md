# Model support

**No model is supported for release yet.** Two models run for development (`realesr-general-x4v3`, "General",
and `4xNomosWebPhoto_RealPLKSR`, "Web photo"; see [model-licensing.md](model-licensing.md)). Each is its own tool
of the shared client, installed and chosen on its own; until the chosen one is installed RePixel reports it as
unavailable, with the shared client's reason.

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
| Web photo | `4xNomosWebPhoto_RealPLKSR` (RealPLKSR) | 4× | **runs, development only**, graphics card only (item 3 does not hold; items 1 and 5 are partial, below) |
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

## `4xNomosWebPhoto_RealPLKSR` on the checklist

1. Licence: weights CC-BY-4.0 (allowed, credit to Philip Hofmann recorded); training data terms not reviewed:
   **decision pending** (development only).
2. Weights: the author's safetensors at Hugging Face revision `49d5da19`, SHA-256 recorded; no conversion.
3. Runner: `repixel-upscale-burn` only (`PlksrBurnRunner`, engine `burn`), on the `craft-ai-engine` contract and
   registered with the shared client. **No processor route**: it needs a graphics card, and installing it where none
   answers is refused with that reason.
4. Contract: input RGB8 sRGB-encoded scaled to 0..1, NCHW `[1, 3, H, W]`; a 3×3 convolution to 64 features, 28
   blocks (channel mixer 3×3 to 128, Mish, 3×3 back to 64; a 17×17 convolution on the first 16 channels;
   element-wise attention; a 1×1 refine; a group norm of 4 groups, ε 1e-5, with per-channel scale and shift; the
   block's input added back), a 3×3 convolution to 48, pixel shuffle ×4, plus the nearest-neighbour enlarged input;
   output clamped to 0..1 and rounded to RGB8; float32. One request is at most 768 × 768 pixels.
5. Validation: within 1/255 of an independent ONNX export of another checkpoint of the same network (see
   [model-licensing.md](model-licensing.md)); not yet against an export of these weights. Tiles are blended (the
   group norm sees the whole tile), and blended against whole is not yet measured on real weights.
6. Hardware: the graphics card through Burn (Metal on macOS, measured on an Apple M4); see
   [hardware-support.md](hardware-support.md).
7. Cancellation and failures: as for the first model (the same pipeline and job paths), tested with stand-ins.

## Pictures that were enlarged before

A picture that was enlarged before (a small photo saved bigger) holds less detail than its pixel count says, and a
model given it as it is sees only blur and returns it unchanged. The pipeline measures this first ("Real detail":
`enhance.set_detail`, the panel, `repixel-cli upscale --detail`): with Auto, it shrinks the centre of the picture
(up to 1024 px) by 2, 3 and 4 and enlarges it back, and takes the largest shrink that loses at most 1.5 grey levels
(RMS); the model then runs on the shrunk picture, in chained passes (at most 3) until the size asked for is reached.
"As is" never shrinks; ½, ⅓ and ¼ force a shrink.

On a 624 × 624 portrait whose face was soft (2026-11-25), Auto found ¼, and the General model then sharpened hair,
brows and eyes where the picture as it is came back unchanged. The web-photo model gave the most detailed hair but
invented wrinkles and smears on a face of about 60 px of real detail. Faces that small need a face-restoration
model, which RePixel does not have yet.
