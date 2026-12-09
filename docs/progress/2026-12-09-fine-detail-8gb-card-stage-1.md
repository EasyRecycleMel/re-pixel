# 2026-12-09 — Fine detail on an 8 GB card: stage 1, measured on the RTX 3070

Stage 1 of making Fine detail (Kandinsky ImageSR 2.0) run on PCs with an 8 GB graphics card: measure only. No code in
the repository changed. Branch `fine-detail-pcs` at `302cbc2`.

The PC: Windows 10 Pro, AMD Ryzen 9 5900X (12 cores), 64 GB of memory (63.9 GB reported), NVIDIA RTX 3070 8 GB
(driver 566.03).

## The model files

The publisher's three files at the revision RePixel pins (`FINE_DETAIL_REVISION`, `44f95143…`), saved under RePixel's
names in `models/cache/kandinsky-imagesr-2.0/`, which git ignores:

| File | Bytes | SHA-256 |
|---|---|---|
| `kandinsky-imagesr-2.0-transformer.safetensors` | 7,929,931,224 | matches `FINE_DETAIL_TRANSFORMER_SHA256` |
| `kandinsky-imagesr-2.0-transformer.json` | 737 | matches `FINE_DETAIL_CONFIG_SHA256` |
| `kandinsky-imagesr-2.0-vae.safetensors` | 167,666,902 | matches `FINE_DETAIL_VAE_SHA256` |

The transformer took 80 s to download. Licences: transformer MIT, VAE Apache-2.0; nothing to accept.

## The real-model test does not run on Windows as written

`cargo test --release -p repixel-upscale-diffusion --test it the_real_model_matches_the_publishers_pipeline` would
print "skipped" and pass without loading anything. Three things in the code stop it off the Mac:
1. The test's `gpu()` is `cfg!(target_os = "macos") && graphics_card_answers()`.
2. `LoadedDiffusion::load_on` returns "This model runs only on a Mac's graphics card for now." for both engines.
3. The Candle engine opens `candle_core::Device::new_metal(0)`. Candle has no processor route here, so the planned
   Candle half (the transformer on the processor) cannot run on Windows.

The owner chose to measure the Burn half in a scratch copy instead.

## How it ran

- **The scratch copy.** The workspace was copied outside the repository, without `target`, `models`, `.git` and
  `samples`. Changes there only:
  - the test's `gpu()` without the Mac condition;
  - `load_on` without the refusal off the Mac;
  - the test's engine list cut to Burn;
  - two timing lines: the load time and each tile's time.
- **The build.** `cargo test --release --offline -p repixel-upscale-diffusion --test it --no-run` took 5 min 33 s.
- **The run.** The test binary ran with `the_real_model_matches_the_publishers_pipeline --exact --nocapture`.
  `REPIXEL_MODELS_DIR` pointed at the repository's `models/cache`, and `REPIXEL_MODELS_REQUIRED=1` was set. The
  publisher's file is quantized to 8 bits as it loads, on the processor, one block at a time.
- **The sampling.**
  - `nvidia-smi -lms 250` logged the whole card for the whole run.
  - The test process's dedicated and shared card memory (Windows' GPU process memory counters) and its RAM were read
    every 250 ms. The counters' first read blocked for 69 s, so they cover 69 s to the end, about 3.7 readings a second.
- **The card beforehand.** A RePixel test window left over from the earlier Faces check was closed first; it held
  about 1.1 GB.

## Result: failed on the first tile, out of card memory

Times are from the start of the test process. Its first 2.5 s are spent starting the card, before loading begins.

| Time | What | `nvidia-smi` used (free), MiB | Process dedicated / shared, MiB |
|---|---|---|---|
| before | | 1,056 (6,963) | |
| 2.5–84 s | loading: read, quantize, send to the card; reported as 81.4 s | rises steadily to 5,928 | 4,138 / 42 at 69 s |
| 84 s | loaded; the first tile (×4, strength 4) starts with the VAE encode | 5,928–6,000 (about 2,000) | 4,954–5,298 / 42 |
| 84.6 s | | 7,417 (602) | 6,387 / 42 |
| 87.7 s | the first "wgpu error: Out of Memory" | 7,745 → 7,217 | 6,900 → 6,372 / 44 |
| 89.5 s | the card's peak | **7,790 (229)** | |
| 90.2 s | the process's dedicated peak | | **7,109** / 524 |
| 99.0 s | the process's shared peak | | 7,022 / **812** |
| 110.7 s | the tile gives up, 26.5 s after it started | 5,798 | 5,101 / 300 |
| 111.1 s | the test fails and the process ends | | |
| after | | 696 (7,323) | |

"After" is lower than "before" because other programs gave back memory meanwhile. The process's peak RAM (private
bytes) was 8.3 GB, at 99 s; the loading phase before 69 s is not covered.

The errors, in order:
1. **83.9 s, at the end of loading: no bf16 in the shader compiler.** Four panics in cubecl's WGSL compiler
   (`cubecl-wgpu` 0.11.4, `to_wgsl.rs:107`): `UnsupportedType("cube.bf16")`. They came on the card's thread during
   autotuning, and loading still finished. On Windows the crate builds Burn without its `vulkan` feature, so kernels
   go through WGSL, which has no bf16. The Burn transformer keeps its activations and attention in BF16. The run never
   reached the transformer, so whether those steps run on this route is not known yet.
2. **87.7 s, 3.3 s into the tile: out of memory.** "wgpu error: Out of Memory" (`device_poison.rs:42`), and the card
   was marked as failed. Three more such panics followed, at 89.6, 90.7 and 94.4 s. Later kernels were skipped as
   needing memory "which carried the failure".
3. **110.7 s: the encode gave up.** The VAE encode's read-back panicked at `vae.rs:377` ("Memory location was never
   initialized"). The runner's guard reported it as "The graphics card stopped while encoding the tile. Try again.",
   and the test's `unwrap` failed.

No device-lost error appeared, and the card stayed usable for other programs. No tile finished, so the test printed
no dB lines.

**Test result: FAILED** (0 passed, 1 failed, in 110.7 s).

## What the numbers say

- **Loaded, the model holds about 4.9 GB of the card:** `nvidia-smi` goes from 1,056 to about 5,950 MiB, and the
  process counter reads 4.95–5.3 GB. That leaves about 2.0 GB free.
- **The VAE encode of one 1024-px tile needs more than that.** When it failed it was about 2.2 GB above the loaded
  model: 7.1 GB dedicated, with 0.5–0.8 GB more spilled into shared memory. On the M4, the VAE's working memory is about
  3 GB.
- **The transformer's working memory was never reached.** It is 1.5–2.3 GB on the M4.
- **Loading the publisher's file took 81 s,** with the 8-bit conversion done on the processor. RePixel's own 8-bit file
  would skip that conversion; not measured here.

For stage 2, which is not started: if the parts take turns, the VAE alone needs its weights plus about 3 GB, and the
transformer alone needs 4.2 GB plus 1.5–2.3 GB. Both are under the 6.9 GB free here, the transformer only just. These
are the Mac's figures, not measured on this card. The bf16 question is separate from memory and needs an answer too:
for example Burn's `vulkan` feature (SPIR-V instead of WGSL), if this driver takes bf16 there, or f16 or f32 in its
place on this route.

## Not done

- The Candle half: Candle has no route on Windows here, only Metal.
- The repository's test as written: on Windows it skips and passes.
- RePixel's own 8-bit file: not made or tried.
- No dB figures, since no tile finished.
- The three model files stay in `models/cache/kandinsky-imagesr-2.0/` for stage 2. The scratch copy and the logs are
  outside the repository.
