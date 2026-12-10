# 2026-12-09 — Fine detail on an 8 GB card: stage 3, round 1

Stage 2 ([2026-12-09-fine-detail-8gb-card-stage-2.md](2026-12-09-fine-detail-8gb-card-stage-2.md)) made the model fit
on an RTX 3070. Its tiles came out 40.7–43.8 dB from the publisher's results, because the transformer computes in f32
there. The owner decided to accept f32 on PCs, with no bf16-rounding emulation.

This round makes the repository's own tests run on PCs and gives the f32 route its own quality bar. The app itself
stays Mac-only.

Branch `fine-detail-pcs`; the same PC (Windows 10 Pro, RTX 3070 8 GB, driver 566.03).

## What changed

1. **A separate quality bar for the f32 route** (`crates/upscale-diffusion/tests/it/main.rs`).
   - `MIN_PSNR` stays 42 dB for the route that rounds to BF16 as the publisher's pipeline does: Candle, and Burn on a
     Mac.
   - The new `MIN_PSNR_F32` is 40 dB, for a transformer computing in f32 because the card has no bf16 (Burn's WGSL
     shaders, off the Mac).
   - The real-model test picks the bar from the new `LoadedDiffusion::computes_in_bf16()`, and prints it with each dB
     line.

   This is a separate bar for a different maths route, not the Mac's bar lowered (shared rule 31). The publisher's
   pipeline rounds to BF16 and this route cannot, so its tiles land about as far from the publisher's as the
   publisher's own two precision settings are from each other: 40.7–46.1 dB (docs/design/kandinsky-imagesr.md). A
   layer done wrong still fails: an encoder in f16 alone falls to about 36 dB.
2. **The tests run on PCs.**
   - The test file's `gpu()` now asks only whether a graphics card answers; it no longer requires a Mac.
   - A new `candle()` check skips what needs Candle off the Mac: `burn_and_candle_draw_the_same_tile`, and the Candle
     half of the real-model test. Candle reaches a card there through Metal only.
   - `LoadedDiffusion` no longer refuses every engine off the Mac. It refuses Candle there with a sentence saying why,
     and loads Burn when a card answers.
3. **The app stays Mac-only.**
   - Until now the runner's refusal was the only check on a run. So `repixel-inference` now asks too, through the new
     `room::fine_detail_offered`. The download and install refusal in `room.rs` uses the same check and is unchanged.
   - Off the Mac, `Inference::status(FineDetail)` and `fine_detail_status()` say "Fine detail runs only on a Mac for
     now…", whatever the shared store holds (a tool carried over from a Mac, say).
   - `start_tile_with` refuses a Fine detail tile with the same sentence.

   The paths checked:
   - **Download:** `Inference::download` stops on the room's refusal before fetching anything.
   - **Install:** `install_fine_detail_from` calls `fine_detail_fits(ON_A_MAC, …)` first. It is reached from the
     download, from `install_fine_detail`, and from `install_upscaler` when a file is the pinned transformer.
   - **Run:** every upscale tile, from the window, the CLI and the automation interface alike, starts in
     `Inference::start_tile_with` (through the enhancement crate). That is the only place the Fine detail tool is
     planned.

   New test: `off_the_mac_fine_detail_does_not_run_for_the_reason_its_download_is_refused` (repixel-inference). With
   the new check switched off, it fails: the status reads "no model is chosen for 'upscale-fine-detail'" instead of the
   Mac-only sentence.
4. **The memory figure with turns** (`memory_for` in `runner.rs`). It now reports what the card holds while it works
   on a tile.
   - **Staying on the card:** the transformer, the VAE and a tile's working memory together, as before.
   - **Taking turns:** the VAE, plus whichever is larger: the VAE's working memory, or the transformer with its step's
     working memory. The step's working memory is the new `STEP_BYTES_PER_PIXEL`, 512 bytes, about 0.5 GB for a
     1024-px tile: the activations in f32 and one attention head's scores.
   - `memory_needed` uses `Turns::for_this_computer()`; a loaded model reports the turns it actually took.

   For the real files the figure is 5.28 GB with turns, against 9.04 GB staying on the card. Stage 2 measured the test
   process at 5.49 GB of the card after the first tile. That count includes the graphics runtime's own memory.

   The turns test now also checks that a model taking turns reports less of the card held than one that stays.

**Docs:**
- `kandinsky-imagesr.md`: the f32 bar beside the 42 dB one.
- `fine-detail-on-burn.md`: "Not done" now says it has run on an RTX 3070.
- The crate's own docs: where Fine detail is refused, and `computes_in_bf16`.

## Checks

- **`cargo xtask ci` passes:** fmt, clippy `-D warnings`, test (250 tests, none failed or ignored), xtask-test,
  egui-fork and layers. With the model files in `models/cache/`, the gate now runs the diffusion crate's card tests
  and the real-model test on the card too (the diffusion tests took 274 s there).
- **The diffusion crate on its own,** with `REPIXEL_MODELS_REQUIRED=1`, one test at a time, in 293 s:
  `cargo test -p repixel-upscale-diffusion -- --nocapture --test-threads=1`. 11 tests, all passed:
  - **6 ran on the card:**
    - the shared conformance suite;
    - tile sizes and refusals;
    - same tile, same result;
    - the 8-bit file against quantizing as read;
    - taking turns;
    - the real model (Burn only).
  - **4 need no card:** the bicubic enlargement, damaged and hostile files, files that are not this model, and
    refusing to convert what is not the publisher's transformer.
  - **1 skipped:** `burn_and_candle_draw_the_same_tile` ("Candle reaches a graphics card only on a Mac").
  - The real-model test's Candle half does not run off the Mac. Nothing in the real-model test skipped for missing
    files.
- **The real model on the RTX 3070** (crops against the publisher's pipeline, bar 40 dB):

  | Tile | dB |
  |---|---|
  | ×4, strength 4 | 43.76 |
  | ×2, strength 4 | 43.40 |
  | ×1, strength 4 | 41.90 |
  | ×4, strength 8 | 40.73 |

  The same figures as stage 2's final run.
- **repixel-inference:** 9 tests passed, the new one included.
  - Its real-model install test still skips off the Mac, since installing is refused there.
  - Its RealESRGAN tests passed at once; their checkpoint is not in `models/cache/`.

## Not done (the next round)

- Lifting the refusal in `room.rs`, and the app's download on Windows.
- How the app learns how much memory a PC's card has. The engine checks `memory_needed` against what the app reads
  as free memory, which is the computer's memory.
- A run in the window.
- `DiffusionRunner::accelerators` still lists Apple only, and the device label still says "Metal GPU". Both are for
  when Fine detail is offered on PCs.
- The Mac has not been re-run after this round. On a Mac the bar stays 42 dB and both engines run as before.
