# 2026-11-25 — Face restoration: what could be used

A survey, no code. Small faces are where RePixel falls furthest short (see 2026-11-25-web-photo-and-real-detail), so
this checks which face models RePixel could run and on what terms.

## Found

- **No face restorer is licence-clean.**
  - GFPGAN, RestoreFormer++ and PMRF publish no licence for their weights. The GFPGAN and RestoreFormer++ questions
    upstream are unanswered.
  - All three, and every other restorer checked, were trained on FFHQ, whose collection is CC BY-NC-SA 4.0.
  - GPEN and CodeFormer are non-commercial.
- **Licence-clean alternatives exist, with limits.**
  - SeedVR2 (Apache-2.0 weights) restores whole pictures generatively, but it is a 3B-parameter model.
  - Philip Hofmann's FaceUp DAT models (CC-BY-4.0) enlarge face crops, but don't say where their training faces came
    from.
- **Face detection is solved in the Craft apps.** PhotoCraft has libfacedetection (BSD-3-Clause) and LightCraft has
  YuNet (MIT) with five-point alignment. Neither is in craft-libs, where the shared rules want it before a third app
  uses it.

Details and sources: docs/model-licensing.md, "Faces".

## Not done

Everything: the choice of path is the owner's (a face pipeline with a bring-your-own model, a licence-clean
generative model, or training a face model on the permissively licensed part of FFHQ).
