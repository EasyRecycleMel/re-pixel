# 2026-11-26 — Check boxes in the image list

The owner asked for a check box at the start of each image row, so several images can be selected without holding a
key, and one in the header.

## Changed

- **A check box on each row** (the framework table's toggle column, announced as a check box named "Select" and the
  file name). It shows whether the image is selected; checking it adds the image to the selection and makes it the
  image shown, clearing it takes the image out (the one shown moves to the nearest selected image). Shift with a
  check selects every image from the one shown to it. The last selected image stays selected. A click on the row
  itself still selects only that image.
- **A check box in the header**, named "Select all images": checked with every image selected, a dash with some of
  them. Checking it selects every image; clearing it leaves the image shown.
- Both go through `image.select_many`; the engine is unchanged.

## Tests

A window test: a row's box adds its image and takes it out again, and the header's box selects every image and goes
back to the one shown.

## Not done

- Checked in one window capture with two images (boxes drawn, the selected row checked); the clicks were checked by
  the window test, not by hand.
