# 2026-11-24 — Phase 0 audit and Phase 1 foundation

## Done

- Audited storytold's public repositories (craft-libs `main` and `next`, craft-ai-integrations, PhotoCraft,
  LightCraft, craft-contrib, craft-common-actions, craft-i18n, craft-fonts, craft-launcher) and searched their
  issues and PRs for upscaling work.
- Selected and verified one revision per shared dependency; framework, AI client and AI widgets compile and run
  together ([dependency-compatibility.md](../dependency-compatibility.md)).
- Workspace with `repixel-core` (L0), `repixel-inference` (L2), `repixel-engine` (L4), `repixel-ui-egui` (L5),
  `repixel` and `repixel-cli`, and an `xtask` gate (fmt, clippy, tests, egui fork, layers).
- Engine command registry: `file.open` (reports unavailable: no decoder yet), `image.list`, `image.select`,
  `image.remove`, `enhance.set_scale`, `enhance.output_size`, `models.status`, `view.set_comparison`.
- Desktop window on the framework shell: options bar, enhancement panel with the shared AI client's real status,
  status bar, empty state.
- AGENTS.md with the synchronized craft-contrib block (checked with craft-common-actions' `house_rules.py check`).

## Verified

`cargo xtask ci` passes locally (macOS, Apple Silicon, Rust 1.100.0). The desktop binary ran for 8 s without
errors. Not verified: Windows, Linux, `cargo deny` (not installed here), any CI workflow (none yet).

## Open questions for the owner

- Weight and training-data licence decision for `realesr-general-x4v3` ([model-licensing.md](../model-licensing.md)).
- Whether to propose upstream: an `image.upscale` runner and RGB image output in craft-ai-integrations; a
  `repixel.tsv` catalog in craft-i18n; coordination with storytold/lightcraft#3493. None was opened.
- Trademark check of "RePixel" before public release.

## Next

Phase 2: `repixel-image-io` over craft-image-codecs (the engine's `ImageProbe`), the open dialog, the queue and a
viewport with zoom, pan and fit.
