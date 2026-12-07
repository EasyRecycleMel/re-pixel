# 2026-12-06 — Step 5 of the high-detail model plan: engine, command line and automation

The owner asked to start step 5 of [design/kandinsky-imagesr.md](../design/kandinsky-imagesr.md).

## Changed

- `repixel-core`:
  - `UpscaleModel::FineDetail` ("Fine detail"), in `EVERY` but not yet `ALL`, so the panel does not list it before
    step 6;
  - `EnhanceSettings::creativity` (0 to 8, default 4; checked) and `creativity_level`.
- `repixel-inference`:
  - the model's role, tiling, windows (`windows`), scales (`native_scales`: 1, 2, 4) and devices;
  - the strength sent as the runner's `creativity` option;
  - the download as `Downloadable::Upscaler(UpscaleModel::FineDetail)`; `models.install` of the publisher's file
    installs it;
  - the tool marked Shipped.
- `repixel-enhancement`:
  - `TileRunner::scales` and `windows_at`;
  - the pipeline picks the smallest native scale that reaches the size asked for (the largest in chained passes);
  - `workload` works out a run's scale, passes and tiles with the pipeline's own planning;
  - `TileOptions::creativity`.
- `repixel-engine`:
  - `enhance.set_creativity`, and `enhance.estimate` (tiles × seconds a tile, measured in the session or the M4's
    typical 40 s, plus about 60 s to prepare the model the first time after start-up);
  - the `fine_detail` download;
  - results record the native `scale` and the `creativity`;
  - with face restoration on, a fine-detail result's faces are resampled rather than enlarged by the model.
- `repixel-cli`: `--model fine-detail`, `--creativity 0-8`, `models download|terms fine-detail`, and the estimate
  printed before each fine-detail picture.
- `repixel-ui-egui`: the new cases (the model's line, choosing it after its download); it is not listed yet.
- Tests:
  - pipeline: a model with several scales runs the smallest that reaches the size, with whole windows, and the
    estimate counts the tiles the run makes;
  - engine: the strength is checked, reaches every tile and is recorded with the scale; the estimate is typical
    before a run and measured after;
  - command line: the strength's range; the three files and their terms.
- Docs: `automation.md`, `architecture.md`, `model-support.md`, `model-integration.md`, the design doc (a "Step 5"
  section).

## Checked

- End to end through `repixel-cli` on the real model, from a scratch store:
  - `models install` of the publisher's transformer converted and registered it.
  - `upscale --model fine-detail --scale 4` of two 384 × 256 pictures printed the estimate before each: first
    typical with the preparing, then measured, 35 s a tile.
  - It wrote both 1536 × 1024 results, with no seam where the two windows meet, at 8.5 GB at peak.
- `cargo xtask ci`: all 6 steps pass.

## Not done

- Step 6, the interface: the panel's list entry, the download confirmation (decision 4), the strength slider and its
  names (decision 2), progress with the time left, and the notice that the detail was drawn by a generative model.
- Step 7, the documents.
- Measured tile times are kept only for the session.
