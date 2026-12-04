# 2026-12-03 — README logo without a tile

The owner wanted the README's logo without the icon's white tile.

## Changed

- `docs/images/repixel-logo.svg` (new): the cube alone on a clear background, the same shapes and gradients as
  `assets/app-icon/repixel.svg` without the tile, its view box fitted to the cube. As an SVG it stays sharp on any
  screen and reads on GitHub's light and dark pages alike.
- README.md shows it at 150 × 165 px in place of `docs/images/repixel-icon.png`, which is removed; ATTRIBUTION.md
  says what it is.

## Checked

- The logo rendered on a white page and on a dark page (GitHub's dark background colour) by Chrome: no tile or
  fringe on either.
