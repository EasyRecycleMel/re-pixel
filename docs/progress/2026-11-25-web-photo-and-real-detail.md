# 2026-11-25 — A second model, and pictures enlarged before

Prompted by a portrait that came back from "Enhance" looking exactly as it went in.

## Why the result looked unchanged

The picture had been enlarged before: 624 px wide, but about 156 px of real detail. A model given it as it is sees
only blur, and the General model's job is to keep what it sees. The fix is to give the model the picture at its real
detail size, not a different setting of the same pass.

## Done

- **Real detail** (`SourceDetail`: Auto, As is, ½, ⅓, ¼): Auto shrinks the picture's centre by 2, 3 and 4, enlarges
  it back and keeps the largest shrink that loses at most 1.5 grey levels; the model then runs on the shrunk picture
  in chained passes (at most 3) up to the size asked for. In the panel ("Real detail"), the engine
  (`enhance.set_detail`), the CLI (`--detail`), and results (`detail`, `passes`). Auto is the default.
- **Web photo model**: `4xNomosWebPhoto_RealPLKSR` by Philip Hofmann (CC-BY-4.0, credited in `NOTICE`,
  `ATTRIBUTION.md` and its name), for photos shrunk and recompressed for the web. RePixel's own RealPLKSR network on
  Burn (`crates/upscale-burn/src/plksr.rs`), written from the paper, the weights' names and shapes, and darktable's
  MIT ONNX graph. Graphics card only.
- **Two models, two tools**: each model is its own shared-client tool (`upscale-image`, `upscale-web-photo`),
  installed and bound on its own; `models install` tells the files apart; `models.status` reports both; the panel,
  `enhance.set_model` and `--model` choose. Installing a model in the window switches to it.
- **Blended tiles** (`repixel_tiling::Blend`): the web-photo network normalises over its whole input, so its tiles
  cannot join exactly; pictures up to 768 px run whole and larger ones are blended over 32 px.

## Measured

- RealPLKSR against darktable's ONNX export run by rten: within 1/255 on a photo-like picture (mean 0.0003).
- The portrait (624 → 2496): General as is, unchanged; General with Auto (¼, two passes), clearly sharper hair, brows
  and eyes, smooth skin; Web photo with Auto, the most detailed hair but invented wrinkles and smears on a face of
  about 60 px. Neither is face restoration.
- Web photo on an M4: about 6.5 s per 624-px picture once warm, 23–25 s for the first of a run (kernel autotune).

## Verified

Unit and integration tests for the changed crates pass, with new ones: RealPLKSR against the ONNX export; the
web-photo file loads, enlarges 4× and is refused by the General runner; it installs as its own tool and runs tiles
through the shared client, leaving the General tool as it was; the engine runs the chosen model at the chosen
detail and refuses a shrink outside 2–4; the panel's two new controls set the engine's state; detail measurement,
chained passes and blending in the pipeline.

## Not done

- Face restoration. Small faces are where the gap to commercial tools is largest; the candidate face models'
  weights are non-commercial or unclear (see docs/model-licensing.md), so it needs its own decision.
- Web photo blended tiles are not measured against a whole-picture run (no visible seam on a 1248-px picture).
- No processor route for the web-photo model; it is not offered where no graphics card answers.
- The web-photo weights' training data terms are not reviewed: development only, like the General model.
