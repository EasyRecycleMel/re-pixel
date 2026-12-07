# 2026-12-06 — Tab no longer stops at the view bar's zoom field

Found during step 6 of the high-detail model plan and fixed on its own: in the window, Tab stopped at the zoom field
of the view bar under the picture. Tab, Shift+Tab and Escape all left the focus there, so the keyboard could not
reach the settings column (the model list, the size, New detail, the sections).

The cause is the framework's zoom field at the pinned craft-libs revision: its Tab rewrites the typed number and keeps
the focus, by design (see [dependency-compatibility.md](../dependency-compatibility.md#the-zoom-field-keeps-tab)).

## Changed

- `repixel-ui-egui`: the view bar shows Zoom Out, the zoom slider ("Zoom", logarithmic, read as the percent) and
  Zoom In, without the typed zoom field. Typed zooms go to the status bar's zoom field, which lets Tab move on. The
  zoom menu items and their shortcuts are unchanged.
- Docs: architecture (the view bar), dependency compatibility (the finding), the step 6 record in the high-detail
  model plan.

## Checked

- New test: from the opened window, Tab passes the view bar's zoom and reaches the settings column, and Shift+Tab
  leaves it again. It fails on the previous view bar (focus stays on "Zoom").
- Changed test: `an_opened_image_is_decoded_in_the_background_and_shown_with_its_zoom` counted two painted zoom
  percentages, the status bar's and the view bar's typed field. It now checks the status bar's painted zoom and that
  the view bar's zoom slider reads the zoom as a percent.
- The Tab order now runs from the picture through Enhance, the view bar, the image list and the navigator to the
  settings column, and around again.
- `cargo xtask ci`.

## Not done

- Not looked at in the real window.
- Nothing filed with craft-libs about its zoom field.
