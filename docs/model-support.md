# Model support

**No model is supported yet.** RePixel reports AI upscaling as unavailable until one is.

A model is supported only when every item below is true and recorded here:

1. Its code and weight licences are reviewed and allowed ([model-licensing.md](model-licensing.md)).
2. Its weights come from the upstream publisher (or a documented conversion of them), pinned by revision and
   SHA-256, in a non-executable format (no Python pickles at run time).
3. It runs through a Craft AI engine runner, on CPU at least.
4. Its input and output contract is documented: tensor shapes, channel order, value range and normalisation,
   colour encoding (gamma sRGB or linear), native scale, padding needs, precision.
5. Its output is validated against the upstream implementation on fixed inputs (largest difference recorded),
   and tiled output against untiled output where both fit.
6. Its behaviour on each claimed hardware backend is measured, and a CPU fallback is disclosed as such.
7. Cancellation and failure behaviour are known and tested.

| Preset | Model | Native scale | Status |
|---|---|---|---|
| Fast | `realesr-general-x4v3` (SRVGGNetCompact) | 4× | candidate: licence decision pending, no upstream runner |
| Standard | `RealESRGAN_x4plus` (RRDBNet) | 4× | candidate after the first model |
| Natural | `RealESRGAN_x2plus` (RRDBNet) | 2× | candidate after the first model |
| Illustration | `RealESRGAN_x4plus_anime_6B` (RRDBNet, 6 blocks) | 4× | candidate after the first model |

Preset names are RePixel's own descriptive words; checkpoints differ in architecture and are added one at a time.
