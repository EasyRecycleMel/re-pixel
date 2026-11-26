# 2026-11-25 — Window layout: settings column, view bar, image table

The owner asked for a window laid out like the professional upscalers they use. Their layout and arrangement were
followed, as craft-contrib `standards/clean-room.md` allows; every control, icon, colour, font and word is the Craft
framework's or our own, and the reference screenshots stay out of the repository.

## Changed

- **Fixed regions instead of the tabbed dock.** The body is the main column and a 340-pt settings column at the
  end edge; the status bar runs under both. `dock.rs` and the stored dock layout are gone. The settings keep whether
  the settings column and the image list show (`interface.sidePanel`, `interface.queue`; settings version 2 drops
  the old `dockLayout`). The Window menu's Enhancement and Queue items show and hide them; Image Info is now a section.
- **Theme.** The framework's built-in Graphite theme: near-black surfaces with a blue accent, so the picture is the
  brightest thing in the window. Light and Match System still apply its light variant.
- **View bar under the viewport.** Open Images (with a plus icon), Open Folder (icon) and the image count at the
  start; the comparison as four icon segments (Original, Enhanced, Split, Side by Side, each named in its tooltip),
  Fit on Screen and the framework's zoom row (percent field, zoom out, slider, zoom in) at the end. The options bar
  is gone.
- **Image list as a table.** Thumbnail and name, original size, scale, output size, model, faces, status and a remove
  button per row. Values an enhancement would use are muted until the image has a result; the status column says
  where it stands in words. Arrow keys move the selection and the selected image follows.
- **Settings column.** The framework's Navigator over the selected image (drag the outline to move the view), then a
  panel: the original and output sizes, then AI Model (each model with a line on what it is for, and "not installed"
  where it is not), Size, Faces (a switch, and a strength slider when on), and Export and Image Info folded. Enhance
  All, Enhance and Export are pinned at its foot: Enhance is the primary button until the image has a result, then
  Export is.
- **Comparison tags** sit in the bottom corners of each pane.

## Tests

The window tests follow the layout: Image Info and Export are opened before their contents are read, the image list
reports "Saved" per row, and the settings test checks the hidden image list is stored. `dock.rs` held two tests of the
stored dock layout (`the_default_layout_survives_a_save_and_load`, `damaged_or_empty_layouts_fall_back_to_the_default`);
they went with the code they tested.

## Not done

- The columns cannot be resized or moved by dragging their edges, and the image list's height is fixed (200 pt, at most
  two fifths of the body).
- In a right-to-left interface the settings column stays at the right.
- Checked headless and by a window capture with two generated images; a result in Split was not captured in the real
  window.
