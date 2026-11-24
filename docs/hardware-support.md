# Hardware support

**Verified today:** the desktop window builds and runs on macOS on Apple Silicon (Rust 1.100.0), and the
`realesr-general-x4v3` runner runs there on the **Metal** GPU (Candle 0.11.1) and on the **CPU**; the two agree
within 1/255. Nothing else is verified: Windows and Linux builds of the runner use Candle's CPU path and have not
been run.

RePixel keeps two questions apart: what draws the window (the framework's wgpu renderer) and what runs a model
(a Craft AI engine). A GPU that wgpu can draw on is not proof that an engine can run a given network on it.

Desired targets, none verified:

| Platform | Inference goal | Upstream engine facts (2026-11-24) |
|---|---|---|
| macOS Apple Silicon | Metal | **verified** (Candle Metal); Burn: wgpu (Metal) |
| Windows / Linux NVIDIA | CUDA or wgpu | Burn: wgpu (Vulkan/DX12); no CUDA build in any Craft engine |
| Windows / Linux AMD, Intel | wgpu | Burn: wgpu (Vulkan/DX12) |
| Any | CPU baseline | Candle CPU (RePixel's runner, the fallback when Metal is missing; verified on macOS only); rten (SIMD), Burn ndarray |
| FreeBSD | CPU | not built |

The runner picks Metal when `Device::new_metal(0)` succeeds and the CPU otherwise. The status bar names the model,
not the device; a diagnostics view showing the device actually used, the precision and any fallback is still to
come. CPU inference is never presented as GPU acceleration.

## Measured speed (2026-11-24, Apple M4, release build, `realesr-general-x4v3`)

| Path | Per source pixel | 580-px tile | Whole jobs (CLI, with decode, warm-up and PNG export) |
|---|---|---|---|
| Candle Metal, float32 | 21 µs | 7.2 s | 960×640 → 3840×2560: 15.9 s; 1920×1280 → 7680×5120: 63.9 s |
| Candle Metal, float16 (tried, not used) | 19 µs | — | — |
| Candle CPU, float32 | 16 µs | — | not measured |

The cost per pixel does not depend on the tile size (196 to 580 px). Candle's Metal convolution (im2col and a matrix
multiply) reaches about 0.1 TFLOPS on this network's 64-channel layers, so here the processor is slightly faster
than the GPU. Metal stays the default because it leaves the processor to the window and the decoders; for
comparison, LightCraft reports about 4 µs per pixel for the same network on its own wgpu runner (Apple M2). Making
inference faster is open work.
