# 2026-12-11 — Linux: General on the graphics card

On Linux the graphics-card route was registered but never preferred, so General ran on the processor even with a
card that answers. It has now run on one Linux PC with an NVIDIA card, and Linux prefers the card like macOS does.

## Changed

- `Inference::prefers_gpu` (`crates/inference/src/lib.rs`) is true on macOS **and Linux** when a card answers. Where
  no card answers, nothing changes: the processor route is bound as before.
- As before, the choice is made at install. A model already bound in the AI store keeps its route; reinstalling it
  (`repixel-cli models download general`) moves it to the card.
- Windows is unchanged: General there still binds to the processor.
- **Docs:** hardware support (what has now run on Linux).

## Measured

One PC: AMD Ryzen Threadripper PRO 3945WX (12 cores), 109 GB memory, NVIDIA GeForce RTX 3090 (24 GB, driver
595.112.07), Ubuntu 24.04.4, kernel 7.0.0-44. Release build of `repixel-cli` at v0.2.1 plus this change.

`samples/sample-original.jpg` (1067×1600) enlarged 4× with General to 4268×6400, each run with its own AI store
(`--ai-store`), wall time from `/usr/bin/time`. The card was shared with another process holding about 13 GB.

| | Route | Seconds | Peak memory (process) |
|---|---|---|---|
| Before (v0.2.1), run 1 | Candle on the processor | 100.2 | 573 MiB |
| Before (v0.2.1), run 2 | Candle on the processor | 83.7 | 572 MiB |
| After, run 1 (fresh store) | Burn on the card (Vulkan) | 11.2 | |
| After, runs 2–4 | Burn on the card (Vulkan) | 10.2, 10.7, 11.4 | 746 MiB |

About 8× faster. The two routes' outputs were compared pixel by pixel: no channel differs by more than 1/255.

## Checked

- `repixel-cli models status` reports "runs on graphics card" with the change and "runs on CPU" without it, each on a
  fresh store.
- **`cargo xtask ci` on this PC:** all six steps passed: fmt, clippy, test, xtask-test, egui-fork and layers (255
  tests).

## Not done

- Only General was run on Linux. The other models were not run there.
- Not run on AMD or Intel cards on Linux, which now also prefer the card when one answers, or on a Linux PC without
  a card.
- The window was not started: the PC has no display.
