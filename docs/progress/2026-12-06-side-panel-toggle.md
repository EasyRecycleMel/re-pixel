# 2026-12-06 — The side panel waits for an image and has its own button

The owner asked for the settings column (the side panel at the end edge) to behave like the image list: hidden when
the app starts with no image, and shown or hidden by a button that stays out of the way.

## Changed

- `repixel-ui-egui`:
  - the side panel shows only while an image is open and it was not hidden; with no image open the window is all
    viewport, and opening images brings it back, as the image list does;
  - a button at the end of the view bar ("Hide Side Panel" / "Show Side Panel", the panel icon) runs the same
    `panels.enhancement` command as Window → Enhancement; it is off while no image is open, as the image list's arrow
    at the other end of the bar is;
  - the command's menu check and enabled state follow the same rule.
- Docs: architecture (the view bar and the settings column).

## Checked

- New test: with no image the side panel is hidden and its button does nothing; an opened image shows it; the button
  hides it and shows it again. It fails on the previous interface (the panel showed with no image).
- Six interface tests that used the side panel with no image now open a small picture first; what they check is
  unchanged. The section opener picks the settings column's header, since the image list has a Faces column too.
- `cargo xtask ci`.

## Not done

- Not looked at in the real window by the agent; the owner is checking it.
