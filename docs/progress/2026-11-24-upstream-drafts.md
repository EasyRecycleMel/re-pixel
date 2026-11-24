# 2026-11-24 — Upstream proposal drafts

## Done

Drafted, not posted, in [docs/upstream/](../upstream/README.md):

- storytold/craft-ai-integrations: a model proposal for Real-ESRGAN General v3 as a built-in `image.upscale`
  route, made with the repository's intake tool (`check` passes at both stages); native runners returning results
  over the 32 MiB inline limit as file handles; a shared overlapped-tiling helper; a second consumer-smoke leg at
  the framework's egui revision.
- storytold/craft-libs: a before/after comparison view on the canvas.
- storytold/lightcraft#3493: a comment asking whether the Real-ESRGAN runner could move into
  craft-ai-integrations after it lands.

Each target was searched for duplicates first. Found on the way: craft-ai-integrations PR #211 (LaMa, open) adds the
first native runner with an RGB image result (inline PNG), so "no image output path" from the Phase 0 audit is now
"no path for results over 32 MiB".

## Not drafted

A craft-i18n catalog (premature for an independent app whose strings still change), the craft-ai-core sync
(tracked in craft-ai-integrations#126), a streaming thumbnail reduction and a horizontal filmstrip (not yet
justified). Reasons are in the drafts' README.
