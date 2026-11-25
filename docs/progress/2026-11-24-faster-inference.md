# 2026-11-24 — Faster inference: Accelerate, and the GPU and CPU together

## Done

- Candle's `accelerate` feature on macOS: the processor's matrix work goes through Apple's Accelerate framework
  (`accelerate-src`, MIT OR Apache-2.0). The CPU path went from 16 to 10.6 µs per source pixel on an Apple M4.
- The runner loads the network on every device it is given and shares each tile's rows between them by their
  measured speed, each part with the network's receptive radius of context, so the parts join exactly. On macOS
  the default is the Metal GPU and the CPU together; `REPIXEL_DEVICES=cpu|gpu|both` overrides it.
- Whole jobs on the M4: 960×640 → 3840×2560 went from 15.9 s to 9.7 s, and 1920×1280 → 7680×5120 from 63.9 s to
  40.5–45.6 s.
- Docs: measured speeds and what they mean (docs/hardware-support.md), the device setting
  (docs/development.md), and the workflow checklist brought up to date (docs/parity-checklist.md), which the AI
  runner change had left stale.

## Measured and not done

- Half precision on Metal: 19 against 21 µs/px, not worth its accuracy risk; not used.
- Sending tiles as raw pixels instead of PNG: the PNG round trip is about 40 ms of a 3–7 s tile; not done.
- The GPU and the CPU together are about 7% faster than the CPU alone in a short test, and clearly faster over a
  whole job (the CPU alone appears to slow down as it heats up). The first tile of a session runs with equal shares
  and is the slowest.

## Verified

`cargo xtask ci` passes. New tests: a tile shared between two devices equals one run exactly (checked to fail when
the parts lose their context rows), and with the real model, Metal and the CPU together match the CPU alone within
1/255. The ONNX cross-check still holds within 1/255 with Accelerate on.

## Next

The real gain needs a better GPU path: the shared Burn engine on wgpu, or LightCraft's wgpu runner moved into a
shared crate (about 4 µs/px reported for the same network).
