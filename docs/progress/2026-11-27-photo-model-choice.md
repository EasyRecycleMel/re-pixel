# 2026-11-27 — A choice of photo model

The owner asked to keep models that are replaced as a choice, with the recommended one as the default, rather than
removing them.

## Changed

- **Preferences → Enhancement → Photo model**: Detailed (recommended; the transformer, 4xBHI DAT2 real) or Faster
  (Real-ESRGAN x4plus, about twice as fast, softer). The main list stays General, Photo, Web photo, Art, Text; the
  Photo row shows the chosen version's state, its line ("the most detail, slower" or "faster, softer") and its
  download.
- The faster version is a model of its own (`UpscaleModel::PhotoFast`, not offered on the list), with its tool under
  x4plus's former id (`upscale-photo`), so an x4plus downloaded before answers for it without a second download.
- An image keeps Photo as its choice; the engine decides which version runs when it queues the enhancement
  (`models.set_photo_version`, set from Preferences at start and when Preferences change), so a change of version
  never mixes two models in one picture.
- CLI: `upscale --photo-version detailed|faster`, `models download photo-faster`; `models status` reports both.

## Checked

- With a store holding x4plus under its former tool and DAT under the new one: `models status` reported both ready;
  Photo ran DAT (48 s for 356 × 356) or x4plus (16 s) as the version asked.

## Tests

An engine test: Photo runs the detailed stand-in by default and the faster one once chosen; naming the faster model
directly leaves the image on Photo.

## Not done

- Not tried in the window (the Preferences page and the Photo row's download for the faster version).
