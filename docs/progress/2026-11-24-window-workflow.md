# 2026-11-24 — The batch and export workflow in the window

## Done

- **Enhance All** (Image menu, ⌘⇧R, the Enhancement panel): every image in the queue without a result, in queue
  order. **Stop All** (⌘⇧.) stops the running job and every waiting one; with more than one job unfinished, the
  status bar's progress offers Stop All.
- **Save each result when it is done** (panel check box, Preferences → Export): Enhance and Enhance All write each
  result as soon as it is made, with the export settings.
- **Export settings** in the panel and on a new Export page of Preferences: PNG or JPEG, JPEG quality, the name
  suffix, and the folder (beside each original, or one chosen with Choose Export Folder…). Export Result uses them.
- **Custom size**: the scale control's Custom entry shows Width and Height fields in pixels; editing one sets that
  edge and keeps the proportions.
- **Queue badges**: waiting, the tile count while enhancing, saving, done, saved, failed, not saved; text in the
  badge, the full sentence in its tip.
- **Devices**: `models.status` says where the model runs ("Metal GPU + CPU"); the panel and the status bar show it.
- **Engine**: `enhance.run` takes an optional `save`; new `enhance.run_all` and `job.cancel_all`; the worker takes
  saves before enlargements; a session keeps up to 4 GiB of results and releases saved ones past that, oldest first
  (never the selected image's or an unsaved one), with `result_released` and a clear reason when a released result
  is asked for. The CLI's `run` waits for every job a command causes, saves included.

## Verified

`cargo xtask ci` passes. New tests: the queue order (saves first), Enhance All skipping finished images and running
all again on request, saves made by a batch, Stop All, the release budget; in the window, Enhance All saving both
images with their queue badges reading Saved, and a typed Custom width setting the size; with the real model, a CLI
batch enhancing and saving two images. The real app ran a three-image batch with the real model and saving on
(window-only captures).

Found and fixed on the way: fields bound to values rebuilt every pass lost what was typed (the field writes its draft
into the value), so the panel now keeps its drafts between passes.

## Not done

- A Save dialog for one result under a name of the user's choosing; the export is named from the original.
- Per-image settings in a batch (every image uses the current size and export settings).
- Releasing an unsaved result, and memory for a single very large result.
