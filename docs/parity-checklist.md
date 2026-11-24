# Workflow checklist

The professional upscaling workflow RePixel aims for, described in our own words, and where each part stands.
✅ done · 🟡 partial · ⬜ not started.

| Area | Item | State |
|---|---|---|
| Workspace | Native window on the Craft framework, options bar, enhancement panel, status bar | ✅ |
| Workspace | Open images (dialog, drag and drop, folder) | ✅ PNG, JPEG, WebP, TIFF |
| Workspace | Queue with thumbnails and per-image status | 🟡 thumbnails and selection; wraps in rows (no horizontal strip component); no per-image processing status yet |
| Workspace | Image information (size, format, depth, colour model, file size, colour handling) | ✅ |
| Viewport | Zoom, pan, fit, actual pixels, large images beyond one texture | ✅ framework canvas |
| Viewport | Original / enhanced / split / side by side | 🟡 original shown; the other modes state that no result exists |
| Enhancement | Model choice through the shared AI picker | ⬜ no upstream runner |
| Enhancement | Scale factors, custom width/height, output size readout | 🟡 factors and width/height in the engine and CLI; output size shown |
| Enhancement | Native AI scale vs. conventional resampling shown separately | 🟡 `ScalePlan` computes it; shown once a model exists |
| Processing | Tiled inference within a memory budget | ⬜ |
| Processing | Progress and cancellation | ⬜ |
| Export | Format, quality, destination, never overwrite the source | 🟡 `write_export` built and tested (PNG/JPEG, sRGB profile, exclusive create); no command until there is a result to export |
| Automation | CLI over the same engine | 🟡 commands, run, inspect, models status |
| Automation | MCP with read/write roots | ⬜ |
