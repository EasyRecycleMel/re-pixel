# Reference tiles

What the runner's tests compare against. Every input is the tests' own scene (`scene()` in `../main.rs`), drawn with
integer arithmetic only so that another language draws the same pixels.

- `bicubic-x4.f32`: the 16-px scene enlarged to 64 px by PyTorch 2.15.0's
  `torch.nn.functional.interpolate(mode="bicubic", align_corners=False)` on the processor, clamped to 0..1, as
  little-endian f32 `[3, 64, 64]`.
- `x4-c4.png`, `x2-c4.png`, `x1-c4.png`, `x4-c8.png`: 256 × 256 crops at (128, 128) of the 1024-px tiles the
  publisher's own code gives for the scene at 256, 512 and 1024 px (×4, ×2, ×1) at strength 4, and at ×4 at
  strength 8.
  - Code: kandinsky-image-sr at commit `908daa1a26cf942b1ecb06a0b02cab5776e39bb6` (MIT). Its per-tile path
    (`KandinskyImageSRPipeline._infer_tiles`) ran in three processes so each fitted in 16 GB: the pipeline's own
    `_encode`, then the transformer called as `_infer_tiles` calls it, then `corrected = lq - t * prediction`
    through the pipeline's own `_decode` and `tensor_to_pil`.
  - Weights: Kandinsky ImageSR 2.0 at revision `44f95143faaac940723baba66e82ad01e8f0cba7`, checked by SHA-256.
  - Precision: the transformer in BF16 (as the baked model requires), the VAE in f32, on the graphics card (PyTorch's
    MPS) of a MacBook Air M4.
