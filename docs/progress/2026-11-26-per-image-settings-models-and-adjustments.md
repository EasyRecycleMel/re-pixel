# 2026-11-26 — Settings per image; Art, Text, Denoise and Compression repair

The owner approved downloading four model files (about 67 MB) and asked for settings per image.

## Settings per image

- `repixel_core::EnhanceSettings` (size, real detail, model, faces, sharpen, denoise, compression repair) is kept per
  image. Every `enhance.set_*` command changes the selected image's settings and those the next image opened starts
  with; other images keep theirs. `enhance.apply_to_all` gives every image the selected one's. `enhance.run_all` runs
  each image with its own settings, and refuses (with the image's name) when one of them cannot run.
- The panel shows and edits the selected image's settings; the image list shows each row's own model, scale, output
  size and faces; Apply to All Images sits under the settings when more than one image is open.
- `repixel-cli upscale` now applies its options before opening the files, so every file starts with them.

## Models

All are downloads from their publishers (decision 0007), pinned by size and SHA-256 (computed from the files, which
matched the sizes GitHub reports and the digests OpenModelDB records), and each is its own shared-client tool:

- **Art**: Real-ESRGAN Anime v3 (`realesr-animevideov3`, BSD-3-Clause, 2.5 MB), the General model's compact network
  with 16 layers; it runs on the same Burn and Candle runners, which read the network's size from the file.
- **Text**: 2x_Text2HD v1 by asterixcool (RealPLKSR at 2×, CC-BY-SA-4.0, 30 MB), converted from its `.pth` on
  install; graphics card only. The tile runner now reports each model's own scale (it said 4× for all).
- **Compression repair**: 1xDeJPG_realplksr_otf by Philip Hofmann (RealPLKSR at 1×, 29 MB): a pass over the source
  before enlarging, blended with it by the strength (`repixel_enhancement::repair`). Its release notes say
  "CC-BY-0.4"; read as CC-BY-4.0, to be confirmed with the author (the web-photo model's release reads the same).
- **Denoise**: Real-ESRGAN's weak-denoise sibling of the General model (`realesr-general-wdn-x4v3`, 4.9 MB), now part
  of the General download. Each runner blends the two sets of weights at the strength a tile asks for (Deep Network
  Interpolation, Wang et al. 2019) and rebuilds its network only when the strength moves. 100 % is the model as
  published, so results are unchanged by default.
- `models.status` reports every model by name, whether the denoise weights are installed, and compression repair.

## Checked

Against a scratch AI store with the files placed (no network): each download installed and reported ready on the
graphics card; Art made a 4× result and Text a 2× one; Denoise at 0 % kept the grain of a noisy test picture that
100 % removed; compression repair at 100 % left visibly less blocking in a JPEG saved at quality 12.

## Not done

- No model for very low-resolution sources: the best licensed candidate (4xBHI_realplksr_dysample_real) needs
  DySample upsampling, which RePixel's RealPLKSR does not have yet.
- The panel's settings column is longer now; a 900-pt window scrolls to reach Faces and below.
- The real network fetch of the new files was not run through the app (the files were placed first).
