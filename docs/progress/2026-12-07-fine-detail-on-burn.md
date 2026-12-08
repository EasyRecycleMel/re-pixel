# 2026-12-07 — Fine detail's transformer on Burn, to compare

The owner chose Burn as the route for Fine detail off the Mac, and wanted it built and compared with today's Candle
version on a Mac before the Windows port, on a branch of its own (`fine-detail-burn`).
[design/fine-detail-on-burn.md](../design/fine-detail-on-burn.md) has the details and the numbers.

## Changed

- New `transformer_burn.rs` in `repixel-upscale-diffusion`: the transformer on Burn, step for step as on Candle.
  - It reads the same 8-bit file, through Burn's block-scaled 8-bit tensors and its attention kernel.
- The runner takes a `TransformerEngine`. `REPIXEL_FINE_DETAIL_ENGINE=burn` picks Burn; Candle stays the default.
  The app does not offer it.
- Quantizing a weight to Q8_0 is one function, `q8_0`, used by the converter and the Burn reader.
- Tests:
  - New: `burn_and_candle_draw_the_same_tile`, on a small model in three weight forms.
  - Changed: the real-model test now checks both engines against the publisher's results.
- Docs: [development.md](../development.md) names the switch.

## Checked

- **Real model, picture.** Both engines are within 46–50 dB of the publisher's pipeline on its reference crops; the
  floor is 42. On a photo, the two engines' tiles are 40.1 dB apart.
- **Real model, speed and memory** (Apple M4, release build, two passes in opposite orders):
  - Burn is about 10–25% slower per tile.
  - Burn's first tile of a session is about 2¼ minutes longer.
  - Peak memory is the same, about 8 GB.
- **The new test catches mistakes.** Two planted ones fail it: a rotation turned the wrong way, and a norm over the
  wrong axis.
- `cargo xtask ci`: all six steps passed. The real-model test ran separately with the model files present.

## Not done

- Not run on Windows, Linux, or any card but the M4's.
- Not offered in the app.
- Kernel measurements are not kept between sessions.
