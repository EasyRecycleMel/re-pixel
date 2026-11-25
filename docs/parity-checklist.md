# Workflow checklist

The professional upscaling workflow RePixel aims for, described in our own words, and where each part stands
(2026-11-24). ✅ done · 🟡 partial · ⬜ not started.

| Area | Item | State |
|---|---|---|
| Workspace | Native window on the Craft framework: menus, options bar, docked panels, status bar, Preferences | ✅ |
| Workspace | Open images (dialog, drag and drop, folder) | ✅ PNG, JPEG, WebP, TIFF |
| Workspace | Queue with thumbnails and per-image status | 🟡 docked queue with thumbnails and selection; no per-image processing badge |
| Workspace | Image information (size, format, depth, colour model, file size, colour handling) | ✅ |
| Viewport | Zoom, pan, fit, actual pixels, large images beyond one texture | ✅ framework canvas |
| Viewport | Original / enhanced / split / side by side | ✅ split divider dragged or moved by keyboard; side by side panes pan and zoom together |
| Viewport | Quick preview of a region before the whole image | ⬜ |
| Enhancement | Model choice through the shared AI picker | 🟡 one model, installed through the shared AI client; no picker in the window yet |
| Enhancement | More models and presets (photo, art, text, low quality sources), face recovery, generative restoration | ⬜ |
| Enhancement | Strength controls (denoise, sharpen, compression repair) | ⬜ |
| Enhancement | Scale factors, custom width/height, output size readout | 🟡 any factor, width, height or exact size in the engine and CLI; the window offers 1, 2, 4, 6 and 8× |
| Enhancement | Native AI scale vs. conventional resampling kept apart | ✅ the model makes 4×, then the result is resampled to the size asked for |
| Processing | Seamless tiles | ✅ exact, no blending (tiled equals whole within 0/255) |
| Processing | Memory budget for very large results | ⬜ |
| Processing | Progress and cancellation | ✅ per tile, in the panel, the status bar and the CLI |
| Processing | GPU acceleration | 🟡 Metal and CPU together on Apple Silicon (about 10 µs per source pixel on an M4); no GPU path on Windows or Linux |
| Processing | Batch over the whole queue | 🟡 the CLI takes many files; the window enhances one image at a time |
| Export | Format, quality, destination, never overwrite the source | 🟡 PNG/JPEG with sRGB profile, suffix, folder, never overwrites; the window exports PNG beside the source (format choice in the CLI) |
| Export | TIFF, 16-bit, keeping metadata and the original colour profile | ⬜ |
| Models | Download and setup from a catalogue | ⬜ install from a local file only (the first model is development only) |
| Automation | CLI over the same engine | ✅ commands, run, inspect, models status and install, upscale |
| Automation | MCP with read/write roots | ⬜ |
| Release | Installers, cross-platform builds | ⬜ |
