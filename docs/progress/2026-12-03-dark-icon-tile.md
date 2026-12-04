# 2026-12-03 — Dark tile for the app icon

The owner did not want the white tile behind the cube in the Dock.

## Changed

- `assets/app-icon/repixel.svg`: the tile shades from #262B38 at the top to #0F121A at the bottom, near-black like
  the app's dark interface, in place of white. The cube is unchanged.
- `assets/app-icon/repixel-1024.png`: re-rendered from the SVG and fitted with `cargo xtask icon`; the packaged
  `RePixel.icns` and the window icon come from it.
- ATTRIBUTION.md: the tile's colour.

## Checked

- A Dock icon with no tile at all is not possible: in a copy of the app bundle whose icon was the cube alone on a
  clear background, macOS 27 drew it on a grey tile of its own (`NSWorkspace` icon of the bundle). The white, dark and
  clear versions were compared that way, and the owner chose the dark one.
- The icon in the repository is byte for byte the one checked in the bundle; `cargo test -p xtask` (the icon fills
  the shape and stays inside it).
