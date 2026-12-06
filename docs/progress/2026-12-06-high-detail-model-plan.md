# 2026-12-06 — Plan for a generative high-detail model

The owner asked whether Kandinsky ImageSR 2.0 could be added, then for a speed test, then for a plan.

## Changed

- `docs/design/kandinsky-imagesr.md` (new): the model (a one-step diffusion transformer of 3.96 billion parameters
  with FLUX.1-schnell's VAE; ×1, ×2, ×4; MIT and Apache-2.0), what a spike measured, how it fits RePixel, the design
  (runner, tiles, commands, interface), seven steps, risks and the owner's decisions.
- `docs/model-licensing.md`: a candidate row with the pinned revision, sizes and SHA-256 of both files.
- `docs/model-support.md`: a "planned" row.

## Checked

- Licences: the repository's SPDX id from GitHub (MIT), the model card (MIT, with an Apache-2.0 VAE from
  FLUX.1-schnell, whose own card says Apache-2.0).
- A throwaway spike outside the repository (Candle 0.11.1 on Metal, MacBook Air M4, 16 GB) ran one 1024-px tile at ×4
  from the publisher's files, checked by SHA-256: VAE encode 15.6 s, transformer 20.9 s warm, VAE decode 30.9 s,
  9.7 GB at peak with the transformer unloaded before decoding. The result was sharp and plausible; the VAE alone
  round-trips within 2.4 levels on average. Candle's convolutions unfold their whole input and its Metal pool frees
  nothing until the queue is drained: without strips and drained queues the VAE reached 16–23 GB.
- Nothing was built in the repository; no command, model or setting was added.

## Not done

- Everything in the plan's steps; the owner's decisions listed there come first for the name and the limits.
