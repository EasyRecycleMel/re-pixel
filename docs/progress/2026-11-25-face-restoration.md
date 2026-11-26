# 2026-11-25 — Face restoration

The owner chose the download route ([decision 0006](../decisions/0006-face-model-downloaded-from-its-publisher.md)):
GFPGAN v1.4 is fetched from TencentARC's own release when the person asks for it and accepts its terms, never shipped.

## Done

- **GFPGAN on Burn** (`crates/upscale-burn/src/gfpgan.rs`, runner `GfpganBurnRunner`, capability
  `image.restore-face`): written from the paper, the StyleGAN2 paper, the weights' names and shapes and an ONNX
  export's operator graph. Against that export run by rten, the largest difference is 0.001 of an 8-bit level. The
  export has two departures from the weights (one random noise draw baked in, and no bias of its own for one style
  convolution); the network follows the weights and the test gives it the export's choices.
- **The checkpoint**: GFPGAN uses PyTorch's older file layout, which Candle's reader does not take. RePixel reads it
  with Candle's pickle interpreter (no code executed) and its own storage reader, every tensor checked against its
  storage (`face_pth_to_safetensors`), with a hostile-input sweep.
- **Faces** (`crates/faces`, new L1 crate): YuNet through LightCraft's `lightcraft-faces` at a pinned commit (a
  departure from shared rule 9 until the detector is in craft-libs), the FFHQ crop rule from the Progressive GAN
  paper, cutting and pasting back with a soft edge and a strength.
- **Pipeline** (`restore_faces` in enhancement): after enlarging, each face of the source is cut out, restored as one
  client job, enlarged by the chosen upscaler when the result shows it much bigger than 512 px, and put back.
- **Download**: the `restore-faces` tool lists GFPGAN (terms must be accepted) and YuNet (MIT) at pinned addresses.
  The engine's `models.terms` shows them; `models.download` (refused without `accept_terms`) runs as a background
  job: fetch through the shared client's downloader, SHA-256 check, convert, load once, register.
- **Engine**: `enhance.set_faces` (on/off and strength), faces counted in results, `models.status` reports `faces`,
  jobs may have no image (downloads), `models.install` takes the GFPGAN checkpoint with the face finder beside it.
- **Window**: a Faces section in the Enhancement panel (Restore faces, Strength, the model or why not, download
  progress) and the Download Face Model window: each file's size, site and terms, "I accept these terms for my own
  use", and Download off until it is ticked. Face restoration turns on when the download it started is done.
- **CLI**: `models terms faces`, `models download faces --accept-terms`, `upscale --faces --face-strength`.

## Measured

On the soft 624 × 624 portrait (Apple M4): eyes, lashes, skin texture and lips come back where the General model
alone left them smeared. The first face of a session takes 30–40 s while Burn prepares the card's kernels; each
face after that about 0.7 s, a whole 4× picture with one face 3.4 s.

## Not done

- The network download itself was not run here: the files were already in `models/cache/` (downloaded with the
  owner's permission), so the test installs placed them first and the download step only checked them. The fetch is
  the shared client's downloader.
- The first-face delay per session is not reduced (see hardware-support.md).
- No processor route for GFPGAN; faces need a graphics card.
- Faces are found in a 640 px view of the picture, so very small faces in very large pictures can be missed.
- Moving LightCraft's detector into craft-libs is a separate change there.
