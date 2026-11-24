# 2026-11-24 — Window rebuilt on the framework's dock, bars and sections

## Why

Looking at the window (a capture of RePixel's own window, nothing else on screen) showed the layout was the
problem, not the framework: the side panel sat in a slot sized for an icon rail (about 40 points, so every word
wrapped and was cut off), the bars and panel were plain egui rows with no padding or grouping, the window was in
light mode, Split was the default comparison with nothing to compare, and the queue's thumbnails were tiny.

## Done

- Dark mode by default.
- The body is the framework's `DockArea`, laid out like its reference editor: the canvas with the queue under it,
  and an end column (300 points, resizable) holding the Enhancement and Image Info panels. Panels can be resized,
  moved and hidden as in the other Craft apps (`crates/ui-egui/src/dock.rs`).
- Options and status bars are framework `Bar`s. The status bar shows the framework's zoom and document readout,
  bound to the canvas view.
- Panels use `Section` and `Field` (label and value rows).
- Original is the default comparison mode. The modes that show a result are disabled with the reason "Needs an
  enhanced result" until a model can run.
- The empty state is centred, and the queue uses large thumbnails.
- `repixel <files or folders>` opens them at start.

## Verified

`cargo xtask ci` passes. Captured the window empty and with a synthetic test image before and after the change.
The headless window test now keys on the status readout, which appears only once the canvas shows the decoded
image.

## Not done

- No menu bar (File, View, Help) or integrated title bar yet.
- The dock layout is not saved between runs (no settings yet).
- The AI model section shows the shared client's raw reason text.
