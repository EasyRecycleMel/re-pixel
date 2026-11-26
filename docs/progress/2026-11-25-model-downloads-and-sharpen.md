# 2026-11-25 — One-click model downloads, and Sharpen

## Done

- **General and Web photo download in one click** ([decision 0007](../decisions/0007-upscale-models-downloaded-from-their-publishers.md)).
  The face model's download path is now one path for all three models (`crates/inference/src/download.rs`):
  each file comes from its publisher's pinned address, is checked against its size and SHA-256, and is installed
  as the model's own tool. `models.download` and `models.terms` take `general`, `web_photo` or `faces`; the
  CLI takes `models download general|web-photo|faces`. In the panel, a model that is not installed shows
  "Download <model> (<size>)" under its line; a click starts it (no terms to accept), its progress shows in its
  place, and the model is chosen when it is done. The face model still opens its terms window first.
  A download of a model already under way is returned instead of a second one; different models queue.
- **Checked** against a scratch AI store with the publishers' files already in place (no network): both downloads
  matched their fingerprints, General's checkpoint was converted, and both models reported ready on the graphics
  card.
- **Sharpen** (`enhance.set_sharpen`, 0 to 100 %; `repixel-cli upscale --sharpen`; the Adjustments section's
  slider): an unsharp mask (Gaussian σ = 1 output pixel, up to 1.5× the detail added back) on the enlarged picture,
  before faces are put back so a restored face is not sharpened twice. It works through a ring of rows, so large
  results need no extra full-size buffers.
- The General model's note no longer says "development only"; its terms state what they are (no terms of their own
  for the weights; trained on collections published for research).

## Researched

Candidate models with licences on the allowlist, for art, text, very low-resolution sources and compression repair,
and the facts of Real-ESRGAN's weak-denoise companion (`realesr-general-wdn-x4v3.pth`, 4 885 111 bytes, BSD-3-Clause,
no published SHA-256). One flag: Philip Hofmann's 2024 RealPLKSR release notes state the licence as "CC-BY-0.4",
evidently a typo for CC-BY-4.0, which his other releases and the model card state; it covers the web-photo model too
and is worth confirming with him.

## Not done

- Denoise and compression repair: each needs a model file that was not fetched (downloads need the owner's go-ahead).
- No new models yet; the candidates above need their files fetched, checked and, for some, a network RePixel does
  not have yet.
- The real network fetch of General and Web photo was not run here (the files were placed first, as for the face
  model's check).
