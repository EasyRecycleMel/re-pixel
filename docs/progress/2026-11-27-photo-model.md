# 2026-11-27 — The photo model (Real-ESRGAN x4plus)

The owner found that faces restore well but animals and landscapes do not, and asked for a model that does better
on them.

## Changed

- **A Photo model**: Real-ESRGAN's `RealESRGAN_x4plus` (RRDBNet, 23 residual-in-residual dense blocks, about 13 times
  the General model's size), the publisher's own choice for photos. In the panel as "Photo" ("Fur, foliage and
  landscapes; more detail, slower"), downloadable in one click from the publisher's GitHub release v0.1.0
  (67 040 989 bytes, SHA-256 `4fa0d389…9df682f1`, BSD-3-Clause code; weights' terms not separately stated, trained on
  DF2K and OST, published for research). Graphics card only.
- **RRDBNet on Burn** (`crates/upscale-burn/src/rrdb.rs`), learned from the ESRGAN and Real-ESRGAN papers and the
  published file's tensor names and shapes; a new runner (`realesrgan-x4plus`) beside the RealPLKSR one. The
  checkpoint is converted to safetensors on install, as the text model's is, and checked by loading it.
- Tiles of at most 384 × 384 source pixels (its activations at 4× are large), blended across 32 pixels: no layer
  normalises over the picture, but its receptive field (347 stacked convolutions) is far wider than any tile's context.
- Engine `DownloadModel::Photo`, CLI `--model photo` and `models download photo`, `models status` reports it.

## Checked

- On three small real photos (356 × 356: rock, grass, coast), against General: the photo model keeps grain in the
  rock that General smooths into flat streaks, and gives grass seed heads a softer, more natural look where General
  paints brush-like strokes. A visible but modest gain; it does not invent detail as generative models do.
- About 8 s per 356 × 356 picture on an M4 (General: under 2 s).

## Tests

A Burn test with the checkpoint from `models/cache/` (skipped without it): the file is recognised as RRDBNet, loads,
enlarges 4× and keeps a bright disc brighter than its background; the RealPLKSR runner refuses it.

## Not done

- Not checked against an independent runtime (no permissively licensed export of it was at hand): item 5 of
  docs/model-support.md is partial.
- The 2× (`RealESRGAN_x2plus`, its input folded by pixel unshuffle) and 6-block anime forms are not read.
