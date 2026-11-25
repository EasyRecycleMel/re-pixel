# Hardware support

**Verified today:** the desktop window builds and runs on macOS on Apple Silicon (Rust 1.100.0), and the
`realesr-general-x4v3` runner runs there on the **Metal** GPU and the **CPU** together (Candle 0.11.1, the CPU's
matrix work through Apple's Accelerate): each tile's rows are shared between them by their measured speed, and the
result matches either device alone within 1/255. Nothing else is verified: Windows and Linux builds of the runner use
Candle's CPU path and have not been run.

RePixel keeps two questions apart: what draws the window (the framework's wgpu renderer) and what runs a model
(a Craft AI engine). A GPU that wgpu can draw on is not proof that an engine can run a given network on it.

Desired targets, none verified:

| Platform | Inference goal | Upstream engine facts (2026-11-24) |
|---|---|---|
| macOS Apple Silicon | Metal | **verified** (Candle Metal together with the CPU); Burn: wgpu (Metal) |
| Windows / Linux NVIDIA | CUDA or wgpu | Burn: wgpu (Vulkan/DX12); no CUDA build in any Craft engine |
| Windows / Linux AMD, Intel | wgpu | Burn: wgpu (Vulkan/DX12) |
| Any | CPU baseline | Candle CPU (RePixel's runner, alone when there is no GPU; verified on macOS only); rten (SIMD), Burn ndarray |
| FreeBSD | CPU | not built |

The runner uses the Metal GPU and the CPU together when `Device::new_metal(0)` succeeds, and the CPU alone otherwise.
`REPIXEL_DEVICES=cpu`, `gpu` or `both` overrides that, for measuring and diagnosing. The status bar names the model,
not the devices; a diagnostics view showing the devices actually used, the precision and any fallback is still to
come. CPU inference is never presented as GPU acceleration.

## Measured speed (2026-11-24, Apple M4, `realesr-general-x4v3`, float32)

Per source pixel, one 580-px tile repeated (release build):

| Path | Per source pixel | 580-px tile |
|---|---|---|
| Candle Metal | 20–21 µs | 6.8–7.2 s |
| Candle Metal, float16 (tried, not used) | 19 µs | — |
| Candle CPU, Candle's own matrix multiply | 16 µs | — |
| Candle CPU with Accelerate | 10.6 µs | 3.6 s |
| **Metal and CPU together** (default) | **9.9 µs** | 3.3 s |

Whole jobs (`repixel-cli upscale`, with decode, warm-up and PNG export; run-to-run spread of about 10%):

| Picture | Metal alone, before | CPU alone, with Accelerate | Metal and CPU together |
|---|---|---|---|
| 960×640 → 3840×2560 | 15.9 s | — | 9.7 s |
| 1920×1280 → 7680×5120 | 63.9 s | 55.7 s | 40.5–45.6 s |

What the numbers say:
- Candle's Metal convolution (im2col and a matrix multiply) reaches about 0.1 TFLOPS on this network's 64-channel
  layers, and even its element-wise passes are slower than the CPU's. With Accelerate, the processor is about twice
  as fast as the GPU here. Half precision does not help.
- Sharing a tile costs about 12% extra work (each part carries 34 rows of context) and the two devices compete for
  memory bandwidth, so together they gain little over the CPU in a short test; over a whole job the shared mode
  stays clearly ahead, likely because the CPU alone heats up and slows down. The shares start equal and follow the
  measured speeds from the second tile on, so the first tile of a session is the slowest.
- A tile's PNG round trip (sending it to the shared client and back) costs about 40 ms against 3–7 s of work, so
  sending raw pixels instead would not be worth it.
- For comparison, LightCraft reports about 4 µs per pixel for the same network on its own wgpu runner (Apple M2).
  Faster still needs a better GPU path: the shared Burn engine on wgpu, or LightCraft's runner moved into a shared
  crate.
