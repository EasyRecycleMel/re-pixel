# 2026-12-02 — Spider app icon

The owner made a picture with ChatGPT's image generation to use as the app icon instead of the drawn landscape.

## Changed

- `assets/app-icon/repixel-1024.png` is now the owner's ink drawing of a jumping spider on a blue tile. The picture
  came as a rounded tile in a black frame; the frame is removed, the tile is scaled down to cover the macOS app-icon
  shape with 8 px to spare, so its own corners and edge fall outside, and everything outside the shape is
  transparent.
- `cargo xtask icon [--frame] PICTURE [FILE]` now fits a picture (PNG) into the shape instead of drawing the
  landscape (whose code is in commit ff0eba9). The picture's opaque part is its tile; with `--frame`, the border's
  colour, wherever it reaches from the border, is a frame and counts as transparent (near-black ink inside the tile is
  not reached, as the tile's edge separates it). A picture whose tile does not cover the shape is refused. The
  supplied picture is not in the repository; the icon holds all of it except a few pixels at its edges.
- The xtask test now checks the icon the app ships: nothing outside the shape, opaque inside it.
- ATTRIBUTION.md records the owner as its maker, with ChatGPT, under the repository's licence; OpenAI's terms give
  the output to whoever made it. They also note that similar output may reach other people, so the icon is not
  guaranteed to be unique.

## Checked

- macOS 27 draws the packaged app's icon at full size with its own rim (`NSWorkspace` icon of a fresh copy of the
  bundle), not on the grey tile. The four corners, enlarged, show none of the black frame.
- The frame removal reaches no pixel inside the tile away from its corners; at a looser tolerance it would leak into
  the ink, so it stays tight (12 per channel).
- `cargo test -p xtask`, clippy and rustfmt for xtask; the full `cargo xtask ci` was not run.

## Not done

- While the app runs, the Dock still shows eframe's default icon (see 2026-12-02-app-icon.md).
