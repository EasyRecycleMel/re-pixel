# Hardware support

**Verified today:** the desktop window builds and runs on macOS on Apple Silicon (Rust 1.100.0), and the
`realesr-general-x4v3` model runs there on the **graphics card through Burn** (wgpu with native Metal shaders): the
route RePixel prefers on macOS. The processor route (Candle, with Apple's Accelerate, sharing tiles with Candle's own
Metal kernels) remains for computers where no card answers. Both match an independent ONNX runtime within 1/255.
Nothing else is verified: on Windows and Linux the graphics-card route is registered where a card answers but not
preferred. Windows installers (x64, ARM64) are built and test-installed on GitHub's runners
([packaging/](../packaging/README.md)), which have no graphics card. On one Windows PC with a card (an NVIDIA RTX 3070,
8 GB), every model but Fine detail has run in the CLI. Photo (both versions), Web photo, Text, Compression repair and
Faces ran through Burn on Vulkan. General and Art ran on the processor through Candle, the route RePixel binds there. In
the window, Photo and General with Faces have run ([2026-12-09](progress/2026-12-09-windows-card-memory-and-window.md),
[2026-12-09](progress/2026-12-09-windows-every-model.md)). Fine detail is refused there before anything is downloaded.
Nothing has run on Linux.

RePixel keeps two questions apart: what draws the window (the framework's wgpu renderer) and what runs a model
(a Craft AI engine). A GPU that wgpu can draw on is not proof that an engine can run a given network on it. On
Windows the two use different interfaces to the same card: the window draws through Direct3D 12 and the models on the
card compute through Vulkan, because wgpu's Vulkan window closed whenever a model kept the card busy for more than a
second.

Desired targets:

| Platform | Inference goal | Upstream engine facts (2026-11-24) |
|---|---|---|
| macOS Apple Silicon | Metal | **verified**: Burn on wgpu with Metal shaders (preferred); Candle Metal with the CPU (fallback) |
| Windows / Linux NVIDIA | CUDA or wgpu | Windows, one RTX 3070 (2026-12-09): Photo, Web photo, Text, Compression repair and Faces ran through Burn on Vulkan; General and Art run on the processor there; not benchmarked. Linux: not run. No CUDA build in any Craft engine |
| Windows / Linux AMD, Intel | wgpu | RePixel's Burn route builds for wgpu (Vulkan/DX12) but has not run there |
| Any | CPU baseline | Candle CPU (RePixel's runner, alone when there is no GPU; verified on macOS only); rten (SIMD), Burn ndarray |
| FreeBSD | CPU | not built |

Which route runs is the shared client's choice for the upscale tool; `repixel-cli models status`, the Enhancement
panel and the status bar name its devices ("Metal GPU", or the Candle route's "Metal GPU + CPU" or "CPU"). On the
Candle route, `REPIXEL_DEVICES=cpu`, `gpu` or `both` overrides the devices, for measuring and diagnosing. The status bar names the model,
not the devices; a diagnostics view showing the devices actually used, the precision and any fallback is still to
come. CPU inference is never presented as GPU acceleration.

## Measured speed (2026-11-24, Apple M4, `realesr-general-x4v3`, float32)

Per tile pixel (context included), one 580-px tile repeated, release build:

| Route | Per pixel | 580-px tile |
|---|---|---|
| **Burn, wgpu with Metal shaders, autotune and fusion** (preferred) | **2.0 µs** | **0.69 s** |
| Burn, wgpu with WGSL, no autotune or fusion | 17 µs | 5.75 s |
| Candle Metal | 20–21 µs | 6.8–7.2 s |
| Candle CPU with Accelerate | 10.6 µs | 3.6 s |
| Candle Metal and CPU sharing each tile | 9.9 µs | 3.3 s |

Whole pictures (`repixel-cli`, dev build, quiet machine):

| Picture | Candle Metal (first runner) | Candle Metal + CPU | Burn on the graphics card |
|---|---|---|---|
| 960×640 → 3840×2560, enhance only | 15.9 s with export | 9.7 s with export | 2.5 s warm; about 7 s for the first picture of a run |
| 1920×1280 → 7680×5120, enhance only | — | — | 9.8–10.2 s warm; 12.7–15.3 s first of a run |
| 1920×1280 → 7680×5120, with PNG export, first of a run | 63.9 s | 40.5–45.6 s | 14.6 s |

End to end that is about 4 µs per source pixel on the graphics card against 16–18 µs before, and the tile's context
borders (34 px each side) are a third of the work at the current 512-px tile cores; larger cores would suit the
graphics card but not the processor route's memory, so the size is the same for both for now.

What the numbers say:
- Burn's speed comes from its build features: `metal` (native Metal shaders, which reach the GPU's matrix units),
  `autotune` (each convolution's kernel chosen by measuring) and `fusion` (element-wise passes joined). Without them
  it was no faster than Candle.
- The first picture of a run pays for autotune: a few seconds, once per tile size. Each picture is cut into tiles of
  one size, so that is once per picture size. Keeping the measurements on disk (Burn's `persistence`) would remove it
  between runs but brings an embedded database with a cloud-sync client, so it is left off.
- Dev builds compile dependencies without debug assertions; with them, the GPU route ran about three times slower.
- Candle's Metal convolution reaches about 0.1 TFLOPS on this network's 64-channel layers; with Accelerate, the
  processor is about twice as fast as Candle's GPU path. Half precision did not help Candle. A tile's PNG round trip
  costs about 40 ms, so raw tiles are not worth it.

## The web-photo model (2026-11-25, Apple M4, `4xNomosWebPhoto_RealPLKSR`, float32)

The graphics card through Burn only; there is no processor route. `repixel-cli upscale --model web-photo`, dev
build:

| Picture | Time |
|---|---|
| 624×624 → 2496×2496, as is, first picture of a run | 23–25 s |
| the same, each further picture of that size | about 6.5 s (about 17 µs per source pixel) |
| 624×624 → 2496×2496, Auto real detail (shrunk ¼, two passes) | 23 s, first of a run |
| 1248×1248 → 4992×4992, as is (four blended tiles), with PNG export | 56 s, first of a run |

The network does about six times the arithmetic of the General model per pixel (28 blocks of 64 features with a
17×17 kernel, against 32 small layers), and runs about eight times slower. The first picture of each size spends
most of its time choosing kernels (autotune, about 17 s here), as the General model does, but longer.

## Faces (2026-11-25, Apple M4, `GFPGANv1.4`, float32)

The graphics card through Burn only; there is no processor route. Release build:

| Step | Time |
|---|---|
| Installing the face model (checking 349 MB against its SHA-256, converting, loading once) | about 5 s |
| Loading it at the first face of a session | about 3 s |
| The first face of a session | about 30–40 s, almost all of it preparing the card's kernels (about 10 s less with Burn's autotune level `minimal`, which is not used: it would change the upscalers' kernels too) |
| Each further face | about 0.7 s |
| 624×624 portrait, 4×, Auto real detail, one face restored (enlarged again by the General model before it is put back) | 41 s for the first picture of a session, 3.4 s for each after it |

The kernels are prepared once per session in the window, but once per run of `repixel-cli`, so restore many pictures
in one call. Keeping Burn's autotune results between sessions needs its `persistence` feature, which is off (it brings
an embedded database with a cloud-sync client).
