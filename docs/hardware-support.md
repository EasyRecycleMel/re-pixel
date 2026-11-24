# Hardware support

**Verified today:** the desktop window builds and runs on macOS on Apple Silicon (Rust 1.100.0). No inference runs
yet, so no inference device is verified on any platform.

RePixel keeps two questions apart: what draws the window (the framework's wgpu renderer) and what runs a model
(a Craft AI engine). A GPU that wgpu can draw on is not proof that an engine can run a given network on it.

Desired targets, none verified:

| Platform | Inference goal | Upstream engine facts (2026-11-24) |
|---|---|---|
| macOS Apple Silicon | Metal | Candle: Metal on macOS only; Burn: wgpu (Metal) |
| Windows / Linux NVIDIA | CUDA or wgpu | Burn: wgpu (Vulkan/DX12); no CUDA build in any Craft engine |
| Windows / Linux AMD, Intel | wgpu | Burn: wgpu (Vulkan/DX12) |
| Any | CPU baseline | rten (SIMD), Burn ndarray, Candle CPU |
| FreeBSD | CPU | not built |

The diagnostics view (Phase 3) will show the device actually used, the backend, the precision and any fallback.
CPU inference is never presented as GPU acceleration.
