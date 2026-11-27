# 2026-11-26 — The image list waits for images

The owner asked for a cleaner empty window: no text in the empty image list, and no list at all until an image is
opened.

## Changed

- **The empty image list's text ("Opened images appear here.") is gone.**
- **With no image open the image list is hidden**; the view bar stays at the foot of the viewport, its arrow off
  (and the Window menu's Queue item off).
- **Opening images shows the list** (every open: the Open dialogs, a drop, the files the app starts with), also after
  it was hidden with the arrow; the arrow still hides it afterwards. Removing the last image hides it again.

## Tests

A window test: no list in an empty window; opening an image shows it; hidden with the arrow, it shows again when
another image is opened. The restart test now checks the settings column (the list no longer shows without images).
