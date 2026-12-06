# 2026-12-06 — Step 1 of the high-detail model plan: measurements

The owner asked to start step 1 of [design/kandinsky-imagesr.md](../design/kandinsky-imagesr.md): measure the VAE on
Burn, the transformer in 8 bits, and a sustained run for heat.

## Changed

- `docs/design/kandinsky-imagesr.md`:
  - a "Step 1" section with the measurements and the choices;
  - the runner design updated (VAE on Burn, encoder f32 and decoder f16; transformer 8-bit on Candle; 9.0 GB peak;
    the first-tile autotune cost and how step 2 tries to avoid it);
  - the whole-picture times, the risks, and decision 5 restated.
- `docs/model-support.md`: the planned row's speed and memory updated.

## Checked

All runs were on a MacBook Air, Apple M4, 16 GB, no fan. They used the throwaway spike outside the repository, under a
memory watchdog, with the publisher's files checked by SHA-256.

- **The VAE on Burn 0.22.1** (native Metal, autotune, fusion):
  - Once warm: encode 4.7 s and decode 10.2 s in f32; 3.5 s and 7.1 s in f16. Candle with convolutions in strips
    took 15.6 s and 30.9 s.
  - The f32 output matches Candle's f32 VAE within one level at one pixel.
  - The first run after start-up pays for autotune: about 2 minutes at the lowest level with the decoder in f16,
    and about 7 at the default level (measured in f32). Autotune's log shows the direct convolution being timed on
    every large shape (up to 27 s for one run); it never wins.
- **The transformer in 8 bits** (Q8_0, quantized as the BF16 file is read, at no measurable cost):
  - 22.3 s per tile with Candle's quantized product, against 20.3 s in BF16.
  - Peak memory 6.5 GB, against 9.4 GB in BF16 (transformer alone).
  - The decoded picture differs from BF16's by 1.1 levels on average (42.4 dB), as fine speckle in the texture.
- **Precision across the pipeline:**
  - An f16 encoder moves the result to 35.5 dB from the f32 reference: it changes the texture the model draws.
  - An f32 encoder with an f16 decoder stays at 42.3 dB.
- **Heat:** twelve tiles back to back (Burn VAE in f16, 8-bit transformer, both loaded):
  - the first tile took 168 s, and tiles 2–12 took 37–44 s each with no upward trend;
  - the thermal state reached "fair" and never "serious";
  - memory peaked at 9.0 GB, with no swapping.
- Nothing was built in the repository, and no dependency was added.

## Not done

- Steps 2–7 of the plan. Step 2 includes trying to call Burn's implicit-GEMM convolution directly, so the first tile
  after start-up skips autotune.
- The mixed setting (f32 encoder, f16 decoder) was timed only on a machine already warm from the heat run.
