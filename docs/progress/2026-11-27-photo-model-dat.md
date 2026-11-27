# 2026-11-27 — The photo model becomes a transformer (DAT)

The owner asked for a transformer model to be ported and compared with the photo model (Real-ESRGAN x4plus), and,
having seen the comparison, to carry on.

## Changed

- **DAT on Burn** (`crates/upscale-burn/src/dat.rs`): the Dual Aggregation Transformer (Chen et al., ICCV 2023),
  learned from the paper, the published weights' names and shapes, and the operator graph of the author's ONNX export
  of `4xRealWebPhoto_v4_dat2` (no other implementation's source was read). Six groups of six blocks alternating window
  attention (8 × 32 and 32 × 8 windows, every other spatial block across the network shifted by half a window with a
  mask) and channel attention, each beside a depthwise convolution with the two weighting each other, a gated
  feed-forward part, and two pixel-shuffle doublings.
- **Photo is now Philip Hofmann's 4xBHI_dat2_real** (CC-BY-4.0, 139 792 588 bytes, made for real photos with noise,
  blur and compression), downloadable in one click from his release; credited in the model's name and in `NOTICE`.
  Its tool has a new id (`upscale-photo-dat`), so a tool chosen for the former model does not answer for it: a person
  who downloaded x4plus downloads Photo again. Tiles of 256 × 256 at most, blended across 32 pixels.
- Real-ESRGAN x4plus is no longer offered; its RRDBNet runner stays (no tool offers it).
- The list stays General, Photo, Web photo, Art, Text.

## Checked

- Against the author's ONNX export run by rten (an independent runtime): within 1/255 on a 72 × 56 picture, which
  exercises the zero padding to a multiple of 32 and the shifted windows' mask. Stage by stage, every block of the
  first group and every group's output agreed to about 1e-6 before the final layer norm.
- Two faults the comparison found: the shift alternates across the whole network, not within each group (with three
  spatial blocks per group the pattern flips from group to group); and two chained `mean_dim` reductions of a
  transposed picture gave wrong values on Burn's GPU backend, so the pooled features are taken in one reduction.
- On three small photos (356 × 356: grass, rock, coast), against x4plus: crisp individual grass blades and seed heads
  where x4plus is soft, rock strata and cracks and texture in the water; a little more contrast. No tile seams on an
  800 × 800 picture.
- Speed on an M4, including loading: about 50 s for a 356 × 356 picture (x4plus 16 s), 120 s for 800 × 800 (x4plus
  55 s).

## Tests

A Burn test checks DAT against the ONNX export (skipped without the files in `models/cache/`). The x4plus test stays,
renamed for the network it checks.

## Not done

- Not tried from the panel's Download button (installed from the same file through the CLI).
- Larger tiles would be faster but need more memory; 256 × 256 was not tuned.
