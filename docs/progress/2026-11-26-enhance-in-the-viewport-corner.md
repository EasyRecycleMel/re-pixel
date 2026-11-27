# 2026-11-26 — Enhance in the viewport's corner, actions on the selection

The owner asked for Enhance to leave the settings column for the viewport's bottom-right corner, its label to follow
how many images are selected, and Export to do the same.

## Changed

- **Several images selected.** The engine keeps a selection (`State::selection`, its lead `selected` the image shown
  and edited). `image.select_many` sets it; the image list takes Shift and Cmd/Ctrl clicks (the framework's table in
  multi-select). Setting changes now apply to every selected image (and to the settings the next image opened starts
  with).
- **Enhance in the viewport's corner**: "Enhance this image" with one image selected, "Enhance N images" with several
  (`enhance.run_selection`: each with its own settings, again when it already has a result); "Stop Enhancing" while
  one of them is being enhanced. The Enhance and Enhance All buttons left the settings column (Enhance All stays in
  the Image menu and the CLI).
- **Export at the panel's foot**: "Export 1 image" / "Export N images" (`export.run_selection`), counting the
  selected images that have a result, or all selected while none has one yet (then off).
- **Comparison tags** (Original, Enhanced) are back at the top corners, so the bottom-right corner is Enhance's.
- The Image menu's Enhance, Stop Enhancing and Export Result act on the selection.

## Tests

An engine test: a change reaches every selected image and no other; the selection enhances and exports together;
removing the lead moves it. A window test: the corner button and Export follow the selection's size, and the corner
button enhances every selected image.

## Not done

- Not checked in a window capture: the capture was refused while this change was made (the display was likely
  asleep).
- The settings panel's controls show the lead image's values when several selected images differ.
