# 2026-11-26 — The image list hides and resizes

The owner asked for the image list under the viewport to fold away for a clean view, to be resizable, and to keep
its size however many images are open.

## Changed

- **An arrow at the start of the view bar** hides the image list (pointing down while it shows) and brings it back
  (pointing up while it is hidden). It runs the Window menu's Queue command, so the choice is the same stored setting
  (`interface.queue`). With the list hidden the view bar stays at the foot of the viewport.
- **A divider between the viewport and the view bar**, named "Resize image list" and read as a slider, sets the
  list's height: dragged, or with the up and down arrows once a click has focused it. It is the app's own egui
  widget, as the comparison's split divider is: the framework's `SplitArea` took the focus of the split divider
  inside it (a press in the area moved focus to the area's handle), so the arrow keys stopped moving that divider. The height is kept in the settings
  (`interface.queueHeight`, 0 for the default of 200 points or 40 % of the body) and comes back with the list and
  the next session. The viewport keeps at least 160 points and the list its header and a row.
- **The list does not grow with more images**: it keeps its height and scrolls.

## Tests

A window test: opening twelve more images leaves the list's height unchanged; the divider moved up by the keyboard
makes it taller; the arrow hides the list (the view bar stays) and brings it back at that height.

## Not done

- Dragging the divider with the pointer was not tried in the real window (the keyboard path is tested). The arrow
  and the capped list were checked in a window capture with eight images.
- Tab does not reach the divider (a click focuses it), as with the comparison's split divider: neither is a
  framework focus stop.
