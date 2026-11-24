# 0005 Viewport and import on shared components

Date: 2026-11-24. Status: accepted.

## Context

Phase 2 needs image import (format detection, orientation, colour profiles, limits), a zoomable viewport for
images larger than one GPU texture, background decoding, native Open dialogs, drag-and-drop and a queue.

## Decision

- **Import and export** go through `craft-image-codecs` (detection, header probe, decode with EXIF orientation
  applied), `craft-cms` (embedded RGB or grey profiles to sRGB for display) and `craft-atomic` (`write_new`:
  exclusive create, never replaces a file), wrapped by `repixel-image-io` with RePixel's limits and naming.
- **The viewport** is the framework's `Canvas` with `RasterDisplay` and the hand tool, fed by a `RasterSource`
  over the decoded image. The framework already does zoom about the pointer, pan, Fit on Screen, 100% with the
  standard keys, a reduced base texture and a detail texture when zoomed in. No `repixel-viewport` crate is
  created: the only RePixel code is the source and the view state (`crates/ui-egui/src/viewport.rs`).
- **Background decoding** uses the host's `JobQueue` (two lanes); dialogs use `craft-dialogs`' `FileService`
  through the host; drops use `DropVeil`; the queue is a `TileGrid`.
- **Thumbnails** use a streaming 8-bit area average in `repixel-image-io` instead of `craft-develop`'s resampler,
  whose `f32` whole-image intermediate would be ~4 GB for a 250 MP source. A streaming reduction is a candidate
  for craft-libs.

## Consequences

- No before/after comparison component exists in the framework, and there is no enhanced result yet: the
  Enhanced, Split and Side by Side modes say there is nothing to compare instead of drawing a placeholder image.
  The comparison viewport proper (shared view across two sources, a divider) lands with the first result.
- `RasterSource::read` runs on the UI thread: the first view of a very large image costs one pass over its
  pixels. Measure before optimising.
- The Open dialog has no parent window (`ShellApp::ui` gets none), so it shows free-standing.
