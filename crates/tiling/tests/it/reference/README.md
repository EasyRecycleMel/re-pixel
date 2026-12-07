# Reference blends

Raw RGB8 files, rows top to bottom, from the publisher's own tiling: `KandinskyImageSRPipeline.__call__` of
kandinsky-image-sr at commit `908daa1a26cf942b1ecb06a0b02cab5776e39bb6` (MIT), run once on the processor with
PyTorch 2.15.0 in a throwaway Python environment.

- The model step (`_infer_tiles`) was replaced by tiles drawn with integer arithmetic (`synthetic()` in `../main.rs`),
  so no model weights were involved. Everything else ran as published: tile positions and padding, the
  boundary-aware Hann window, accumulation, division by the summed weights, cropping, and conversion to 8 bits.
- The output tile side was 64, with the pipeline's quarter overlap.
- The cases:
  - `x4-50x38.rgb`: a 50 × 38 picture at 4×, 200 × 152 out, twelve windows;
  - `x4-10x7.rgb`: a 10 × 7 picture at 4×, 40 × 28 out, one window over the padded picture;
  - `x2-45x30.rgb`: a 45 × 30 picture at 2×, 90 × 60 out, padded in height and two windows across.
