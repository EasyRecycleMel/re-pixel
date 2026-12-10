# 2026-12-09 — Fine detail on an 8 GB card: stage 2, the transformer and the VAE take turns

Stage 2 of making Fine detail (Kandinsky ImageSR 2.0) run on PCs with an 8 GB graphics card. Stage 1
([2026-12-09-fine-detail-8gb-card-stage-1.md](2026-12-09-fine-detail-8gb-card-stage-1.md)) found two problems:
- the loaded model and the VAE's working memory do not fit on the card together;
- Burn's shaders on this route (WGSL) have no bf16.

Branch `fine-detail-pcs` at `cb96fd2`, on the same PC: Windows 10 Pro, Ryzen 9 5900X, 64 GB, RTX 3070 8 GB (driver
566.03).

Fine detail is still refused off the Mac, in `crates/inference/src/room.rs` and in the runner's load. Nothing here
changes that.

## What changed

All in `crates/upscale-diffusion`.

1. **Turns** (`runner.rs`): new `Turns` (`Off`, `On`), `LoadedDiffusion::load_taking_turns` and `turns()`.
   - With `On`, the Burn transformer's weights are read into the processor's memory (`HostTransformer`).
   - For each step they go to the card block by block. After the step they are dropped, and the card's pages are given
     back before the VAE decodes.
   - `load_on` takes `Turns::for_this_computer()`: off on a Mac, whose card shares the system's memory, and on
     elsewhere.
   - The Candle engine and the Mac's default are unchanged.
2. **No bf16 where the card has none** (`transformer_burn.rs`): the activations are BF16 where Burn's device computes in
   it (Metal), and f32 elsewhere. This ends stage 1's shader-compile panics (`UnsupportedType("cube.bf16")`).
3. **Attention one head at a time**, through Burn's plain attention with the scale given (as before). The heads are
   independent, so it is the same attention. One call for all 20 heads would hold 20 × 4096² scores, twice over with
   the softmax: 2.7 GB in f32. One head holds about 0.13 GB.
4. **The waiting 8-bit weights kept at their size.** Burn's `TensorData::quantized` grows its buffer to about twice
   the values while appending the scales. A copy of exactly its bytes halves what waits in memory: about 4.4 GB
   instead of about 8 GB.

Loading without turns (the Mac's path) now reads through the same host-side types and sends each block to the card as
it is read, so it holds no more than before.

**Test:** `taking_turns_with_the_vae_draws_the_same_tiles` loads a small synthetic model both ways. Over three tiles
(16, 32 and 16 px), it checks that taking turns gives byte-identical tiles to staying on the card.

## How it ran

The same scratch copy and sampling as stage 1. In the copy only:
- the test's `gpu()` without the Mac condition;
- the load without the refusal off the Mac;
- the real-model test cut to Burn, with timing lines.

The final run also printed every tile's dB instead of stopping at the first one below the test's 42.

- **The 8-bit file.** The transformer was RePixel's own 8-bit file
  (`kandinsky-imagesr-2.0-transformer-q8.safetensors`, 4,243,530,488 bytes). It was made in the scratch copy with the
  crate's `quantize_transformer`, and its SHA-256 matches `FINE_DETAIL_Q8_SHA256`. Like the other model files, it is in
  `models/cache/`, which git ignores.
- **The counters.** The counters' slow first read (69 s in stage 1) now happens before the test starts, so the
  sampling covers whole runs, about 3.7 readings a second.
- **Synthetic tests on the card.** All 9 tests that need no Candle and no real model pass on the RTX 3070 in the
  scratch copy, the new one included.

## Results

Each run loaded in 3–5 s and took turns. Tiles are listed in the test's order: ×4, ×2 and ×1 at strength 4, then ×4
at strength 8. The first tile includes Burn's kernel measurements (autotune).

| Run | Attention | Tile times | dB from the publisher | Card during the step |
|---|---|---|---|---|
| 1 | 20 heads at once, Burn picks the kernel | 149, 98 s, then **device lost** in the ×1 tile | 43.76, 43.44 | 7.2 GB + 0.57 GB spilled to shared memory |
| 2 | 4 heads at a time, Burn picks | 128, 103, 104, 103 s | 43.76, 43.44, 42.07, 40.80 | 7.2 GB + 0.25 GB spilled (6.0 GB in the first tile) |
| 3 | 1 head, Burn picks | 233, 203, 203, 203 s | the same | 5.95 GB, no spill |
| 4 (final) | 1 head, plain attention | **74, 44, 44, 48 s** | **43.76, 43.40, 41.90, 40.73** | **5.2 GB, no spill** |

Run 1 still held the doubled host copy (about 8 GB). Runs 2 and 3 left out the scale, which let Burn's
autotuner choose its attention kernel. The step then took 65 s (run 2) and 167 s (run 3), against about 9 s with its
plain attention (run 4).

Run 4 was made twice: first as the test is, which stops at the ×1 tile (41.90 dB), then printing every tile.

The final run in detail:
- **Each tile after the first: about 44–48 s.** From the memory trace, roughly:
  - encode: about 12 s;
  - sending the weights to the card: about 3 s;
  - the step: about 9 s;
  - decode: about 19 s.

  On the Mac, a tile on Burn took 45–51 s.
- **The card, after the first tile:**
  - 1.1 GB between tiles (the VAE);
  - up to 4.2 GB while the VAE works;
  - 5.2 GB during the step;
  - shared memory at its 60 MB baseline throughout.
- **The first tile** once reached 7.08 GB with 0.3 GB spilled, for under a second, at the end of its step (Burn's
  kernel measurements). `nvidia-smi` showed 7,768 of 8,192 MiB used then, the desktop's 0.7 GB included.
- **The processor's memory:** about 4.4 GB for the waiting weights.
- **Errors:** no out-of-memory error and no device loss. Runs 1 and 2 each had an out-of-memory panic on the card's
  thread during the first tile, which still finished.

## What the numbers say

- **Fine detail fits on an 8 GB card when the parts take turns,** with about 2 GB of the card to spare after the first
  tile. It runs at the Mac's speed.
- **The picture is further from the publisher's than on the Mac:**
  - 40.7–43.8 dB here, against 46–50 dB for Burn on the Mac;
  - two of the four tiles are below the real-model test's 42 dB: ×1 at strength 4 (41.90) and ×4 at strength 8
    (40.73).

  The likely cause is f32 in place of BF16: the Mac's Burn path rounds to BF16 where the publisher's pipeline does,
  and this route cannot. This was not isolated; kernels could also accumulate differently here.

  The publisher's own two precision settings are 41–46 dB apart (fine-detail-on-burn.md), so the gap is about that
  size. The repository's test is unchanged; it skips off the Mac.
- **Ways to close the gap, none tried:**
  - BF16 rounding on this route. Cubecl's Vulkan (SPIR-V) route can convert to bf16 only with the
    `VK_KHR_shader_bfloat16` extension, and whether this driver has it is not known. Burn 0.22 cannot reinterpret a
    float's bits, so rounding with integer operations is not available either.
  - Rounding to BF16's precision with f32 arithmetic. A shader compiler may fuse or reorder such arithmetic.
  - Accepting f32 on PCs, with the test judging PCs by its own figure. That would be a change to the test, so it is
    the owner's call.

## Not done

- **Fine detail stays refused off the Mac.** Enabling it on PCs is a separate step.
- **The model's memory report.** `memory_for`, which reports what the loaded model holds, still counts the transformer
  on the card; with turns it waits in the processor's memory.
- **The Mac was not re-measured.** Attention one head at a time and the new load path run there too. The real-model
  test on the Mac checks both against the publisher.
- **No Candle half and no app window run here.** The repository's real-model test as written still skips on Windows.
- **`cargo xtask ci` passes:** fmt, clippy, 249 tests, xtask tests, egui-fork and layers. On Windows the diffusion
  crate's card tests, the new one included, return early because of their Mac check. They ran on the card only in the
  scratch copy.
- **Left outside the repository:** the scratch copy and the logs. The model files stay in `models/cache/`.
