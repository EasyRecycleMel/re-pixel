# Workflow checklist

The professional upscaling workflow RePixel aims for, described in our own words, and where each part stands
(2026-11-24). ✅ done · 🟡 partial · ⬜ not started.

| Area | Item | State |
|---|---|---|
| Workspace | Native window on the Craft framework: menus, options bar, docked panels, status bar, Preferences | ✅ |
| Workspace | Open images (dialog, drag and drop, folder) | ✅ PNG, JPEG, WebP, TIFF |
| Workspace | Queue with thumbnails and per-image status | ✅ thumbnails, selection, and a badge per image: waiting, tile count, saving, done, saved, failed |
| Workspace | Image information (size, format, depth, colour model, file size, colour handling) | ✅ |
| Viewport | Zoom, pan, fit, actual pixels, large images beyond one texture | ✅ framework canvas |
| Viewport | Original / enhanced / split / side by side | ✅ split divider dragged or moved by keyboard; side by side panes pan and zoom together |
| Viewport | Quick preview of a region before the whole image | ⬜ |
| Enhancement | Model choice through the shared AI picker | 🟡 one model, installed through the shared AI client; no picker in the window yet |
| Enhancement | More models and presets (photo, art, text, low quality sources), face recovery, generative restoration | ⬜ |
| Enhancement | Strength controls (denoise, sharpen, compression repair) | ⬜ |
| Enhancement | Scale factors, custom width/height, output size readout | ✅ 1, 2, 4, 6 and 8×, or Custom width or height in pixels (in proportion); exact sizes in the engine and CLI |
| Enhancement | Native AI scale vs. conventional resampling kept apart | ✅ the model makes 4×, then the result is resampled to the size asked for |
| Processing | Seamless tiles | ✅ exact, no blending (tiled equals whole within 0/255) |
| Processing | Memory budget for very large results | 🟡 saved results are released past 4 GiB (oldest first); one very large result is still held whole |
| Processing | Progress and cancellation | ✅ per tile, in the panel, the status bar and the CLI |
| Processing | GPU acceleration | 🟡 Metal and CPU together on Apple Silicon (about 10 µs per source pixel on an M4), shown in the panel and status bar; no GPU path on Windows or Linux |
| Processing | Batch over the whole queue | ✅ Enhance All (window, `enhance.run_all`, CLI), Stop All, each result saved as it is made when asked |
| Export | Format, quality, destination, never overwrite the source | ✅ PNG or JPEG with quality, name suffix, beside each original or a chosen folder, sRGB profile, never overwrites; in the panel, Preferences and the CLI |
| Export | TIFF, 16-bit, keeping metadata and the original colour profile | ⬜ |
| Models | Download and setup from a catalogue | ⬜ install from a local file only (the first model is development only) |
| Automation | CLI over the same engine | ✅ commands, run, inspect, models status and install, upscale |
| Automation | MCP with read/write roots | ⬜ |
| Release | Installers, cross-platform builds | ⬜ |
