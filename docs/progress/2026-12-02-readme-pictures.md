# 2026-12-02 — README pictures

The owner asked for the icon and a before/after screenshot in the README.

## Changed

- The README opens with the app icon (its tile without the macOS margin, 256 px, shown at 112 px in a centred header), then a capture of RePixel's window in Side by
  Side view: a public-domain photo of a barn owl (Peter Pearsall/USFWS, Wikimedia Commons), shrunk to 400 × 305 px
  with grain and heavy JPEG compression added, beside its 4× enlargement with the Photo model.
- Below it, the owl's face at the same size enlarged by ordinary resampling and by RePixel, so the difference shows
  at full size (`docs/images/`).
- `ATTRIBUTION.md` records the photo's source and licence, how it was roughened, and how each picture was made.

## Checked

- The window was captured by its id, with isolated settings and AI folder; it shows only the owl.
- The close-ups come from `repixel-cli upscale --model photo` on the same file the window enlarged.
