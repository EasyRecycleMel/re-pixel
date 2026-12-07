# 2026-12-06 — Step 3 of the high-detail model plan: tiles

The owner asked to start step 3 of [design/kandinsky-imagesr.md](../design/kandinsky-imagesr.md): tiling for a model
that takes one tile size.

## Changed

- `repixel-tiling`:
  - `Windows` (side and stride; `quarter_overlap`) and `plan_windows`: fixed square windows placed as Kandinsky
    ImageSR's pipeline places them. The first sits at 0, and one more sits flush with the end when the steps fall
    short.
  - `pad_edges`: a picture smaller than a window grown by repeating its last column and row.
  - `Blend::add_hann`: a Hann window over each tile, kept at full weight on the half of each side that lies on the
    picture's border, next to the existing linear fade.
  - A new error, `TileError::Window`.
- `repixel-enhancement`: `TileRunner::windows()` (default `None`).
  - A runner that answers it is tiled in windows: each pass padded to at least one window, blended with the Hann
    window and cropped back.
  - Upscaling, repair and the face path share one plan (`plan_pass`).
  - Runners without windows are tiled as before.
- Tests:
  - tiling: windows cover the picture flush with its edges (property); Hann-blended windows of a pointwise model give
    the whole run (property); padding repeats the edge;
  - tiling, against fixtures: the blend matches the publisher's own tiling;
  - enhancement: a windowed model gets whole windows and blends seamlessly; a picture smaller than a window runs
    once, padded, and comes back at its size, equal to the run on the whole padded picture.
- Fixtures in `crates/tiling/tests/it/reference/`, with a README and a row in `ATTRIBUTION.md`.
- `docs/architecture.md`, `docs/model-integration.md` and the design doc (a "Step 3" section).

## Checked

- The publisher's `KandinskyImageSRPipeline.__call__` (commit `908daa1`, MIT) ran once on the processor with its
  model step replaced by integer-drawn tiles, different in every window. The cases: twelve windows at 4×, one window
  over a padded picture, and padding one way with two windows the other at 2×.
- RePixel's blend of the same tiles is within one level everywhere: the publisher truncates to 8 bits where RePixel
  rounds.
- Turning off the border's full weight, or changing the stride, puts it 245 levels or more off, so the test sees both.
- `cargo test -p repixel-tiling -p repixel-enhancement`: all pass. `cargo xtask ci`: all 6 steps pass.

## Not done

- The real model over a picture of several windows: the per-tile result (step 2) and the tiling are each checked
  against the publisher; they meet in step 5, when the model is wired into the pipeline.
- Steps 4–7 of the plan.
