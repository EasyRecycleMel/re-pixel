# 2026-11-25 — Split comparison fixed, Space shows the original

## Fixed

- **Split showed the result on both sides.** Both pictures were painted into the canvas's shared picture layer, whose
  clip is the whole canvas, so the result's clip at the divider was ignored and it covered the original everywhere.
  The result now paints in place under the divider's clip; the original stays in the picture layer under it. A
  window test checks that the result is cut at the divider and the original is drawn whole (it fails without the fix).

## Added

- **Hold Space to see the original.** While Space is held, the viewport shows the original in place of the chosen
  comparison (Enhanced, Split or Side by Side), at the same place and zoom, with an "Original" tag; letting go brings
  the comparison back. The comparison setting itself does not change. It works while the pointer is over the image or
  no control has the keyboard focus, never while a text field takes typing; the press is taken before the window is
  drawn, so a focused button is not pressed by it too. Screen readers hear "Showing the original".

## Not done

- No menu item or tooltip names the Space shortcut yet.
