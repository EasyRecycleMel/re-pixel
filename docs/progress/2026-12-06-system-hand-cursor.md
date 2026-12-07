# 2026-12-06 — The system's hand over the picture

The owner disliked the hand shown over the picture: the Craft framework's hand tool draws its own hand out of rounded
blocks. Shown five choices side by side (the system's hand, three hands from the app's icon set and four-way arrows),
the owner chose the system's hand.

## Changed

- `repixel-ui-egui`: the viewport runs the framework's hand tool inside `SystemHand`, which keeps all of its panning
  and shows the system's open hand over the picture and its closed hand while a drag pans it (on macOS, the hands
  every app uses). The framework's tool is unchanged for other apps.

## Checked

- New test: over the picture the cursor is the system's open hand, while dragged the closed hand, and the open hand
  again once let go. It fails on the previous viewport (the framework's drawn hand).
- `cargo xtask ci`.

## Not done

- A drag with the middle button pans through the framework's own lent hand; in the headless window it asked for no
  cursor at all, so it was left as it is.
