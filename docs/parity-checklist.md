# Workflow checklist

The professional upscaling workflow RePixel aims for, described in our own words, and where each part stands.
✅ done · 🟡 partial · ⬜ not started.

| Area | Item | State |
|---|---|---|
| Workspace | Native window on the Craft framework, options bar, enhancement panel, status bar | 🟡 shell and empty state |
| Workspace | Open images (dialog, drag and drop, folder) | ⬜ |
| Workspace | Queue/filmstrip with thumbnails and per-image status | ⬜ |
| Viewport | Zoom, pan, fit, actual pixels | ⬜ |
| Viewport | Original / enhanced / split / side by side | 🟡 mode is engine state and selectable; no viewport yet |
| Enhancement | Model choice through the shared AI picker | ⬜ no upstream runner |
| Enhancement | Scale factors, custom width/height, output size readout | 🟡 factors and width/height in the engine and CLI; output size shown |
| Enhancement | Native AI scale vs. conventional resampling shown separately | 🟡 `ScalePlan` computes it; shown once a model exists |
| Processing | Tiled inference within a memory budget | ⬜ |
| Processing | Progress and cancellation | ⬜ |
| Export | Format, quality, destination, never overwrite the source | ⬜ (contracts only) |
| Automation | CLI over the same engine | 🟡 commands, run, models status |
| Automation | MCP with read/write roots | ⬜ |
