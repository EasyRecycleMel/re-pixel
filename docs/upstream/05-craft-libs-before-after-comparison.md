## Problem

Apps that change a picture need to show it against the original: the same view, the same zoom and pan, one
picture on each side of a divider or side by side, and a key that shows the original while held. The framework's
canvas has the parts (`Canvas`, `RasterDisplay`, `SplitViews` with `SplitViews::follow` for linked views) but no
comparison view, so each app writes its own:

- **LightCraft** has one in its interface crate: `BeforeAfter` in `crates/ui-egui/src/state/view.rs` with
  `Off`, `Original` (held `\`), `SideBySide`, `Split`, `TopBottom` and `SplitTopBottom`, and the clipping in
  `crates/ui-egui/src/region.rs` (`window_clip`). storytold/lightcraft#3842 fixed a zoom-window bug in it.
- **craft-imaging**'s raw develop UI has its own momentary "show before" command, `RawDevelopCommands::Before`
  (`kind = "momentary"`, default key `Y`).
- **RePixel** (an independent upscaler on the framework) needs Original, Result, Split and Side by Side over two
  rasters of different sizes (the source and a 2× or 4× result), aligned in document space.

The repeated parts are the hard ones: one view state shared by two sources whose pixel sizes differ, a draggable
divider that stays put while zooming, keyboard access to the divider, and the accessible names of the two sides.

## Proposal

A comparison view in `craft-ui-canvas`:

- **Two sources, one view.** A `before` and an `after` `RasterSource`, each with its document-space rect, so a 4×
  result lines up with its 1× source; one `CanvasView` drives both.
- **Modes:** after only, before only, vertical split, horizontal split, side by side, and above-below. Side by
  side and above-below reuse `SplitViews` with followed views.
- **Divider:** draggable, keyboard-movable (arrow keys when focused), its position a `Bind<f32>` in 0..1 of the
  view, with labels for each side the app supplies.
- **Momentary original:** a command with `kind = "momentary"` that shows `before` while held, as
  `RawDevelopCommands::Before` does.
- **Commands** for each mode, so menus, keys and automation reach them.

The app keeps its documents and decides what "before" and "after" are; the component holds no document state.

## Done when

- Stories for each mode, with sources of different pixel sizes.
- Trials: the divider keeps its document position when zooming; both sides show the same document point under the
  pointer; the momentary command restores the previous mode on release; Tab reaches the divider and arrows move
  it; each side has a name.
- LightCraft can replace `BeforeAfter` with it without losing a mode (assessed by LightCraft's maintainers).

*Filed from RePixel, an independent upscaling app built on the Craft framework.*
