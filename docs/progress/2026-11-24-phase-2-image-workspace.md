# 2026-11-24 — Phase 2: image workspace

## Done

- `repixel-image-io` (L1) over `craft-image-codecs`, `craft-cms` and `craft-atomic`: bounded reads, header-only
  probes (format from the signature, upright size, depth, colour model), import limits checked before any pixel
  is allocated, decode with EXIF orientation applied, embedded RGB/grey profiles converted to sRGB for display,
  streaming area-average thumbnails, exports that never replace a file and never land on the source.
  Opens PNG, JPEG, WebP and TIFF (first page); other formats are refused by name.
- Engine: the real codec probe (`Services::standard`), `file.open_folder` (skips and reports non-images),
  `image.inspect`, richer image summaries. Reports still carry file names only.
- Desktop: background decoding on the host's job queue (selected image full size, others thumbnail only),
  viewport on the framework canvas (zoom, pan, Fit on Screen, 100%, large images through its base and detail
  textures), Open Images / Open Folder (craft-dialogs, ⌘O / ⇧⌘O), drag and drop, a queue of thumbnails, an image
  information panel, zoom in the status bar. Enhanced, Split and Side by Side say there is no result yet.
- CLI: `repixel-cli inspect <files>`.

## Verified

`cargo xtask ci` passes (91 tests). New tests: EXIF orientation 6 turns a 16×8 JPEG into an upright 8×16 with
the right halves; a Display P3 PNG is converted; a 60 000² header is refused before allocation; a hostile-bytes
sweep never panics; exports number upward and never touch the source; the whole window runs headless in the
framework's fixture through open → background decode → canvas with a zoom readout, the no-result state and a
decode failure. The desktop binary ran 7 s with no log output. Not verified: Windows, Linux, real trackpad and
dialog interaction (driven by hand, not by tests), very large images' first-view cost.

## Follow-ups

- Comparison viewport (shared view over two sources, divider) and export commands once a result exists (Phase 3).
- A horizontal filmstrip: the framework's `TileGrid` wraps in rows.
- Streaming thumbnail reduction is a candidate for craft-libs.
