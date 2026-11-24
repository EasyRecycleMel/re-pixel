### Problem

`consumer-smoke/` checks the recipe an app copies to adopt `craft-ai-egui`, with the egui family patched to
`6d518fc799681571963842f95b55a6b68431b15a` (the revision craft-libs `main` uses). Apps built on the Craft
framework (the `craft` facade on craft-libs `next`, which PhotoCraft uses) must patch egui to
`craft::egui_fork::REV`, currently `f5025284445ea19c35f746d96fc0b75468b3f560`, and their xtask fails any other
revision (`craft::egui_fork::check_lockfile`). An app's `[patch]` applies to the whole workspace, so such an app
compiles `craft-ai-egui` against `f5025284`, a revision this repository does not check.

Today it works. At craft-ai-integrations `a822ad5b` and craft-libs `5c5e0d52`, an app workspace with the facade
(`ui-app`), `craft-ai-client` and `craft-ai-egui` builds with one copy each of egui, eframe, winit, wgpu and
`craft-ai-core`, and `ai_status` draws a real `RoleStatus` in a headless egui frame. One fork-specific detail showed
up: at `f5025284`, a frame's `TexturesDelta` must be applied or cleared before it is dropped (a debug assertion), so
a headless test has to `clear()` it.

Nothing guards this. If either revision moves to an API the other lacks, the first to notice is an adopting app.

### Proposal

Run the consumer smoke at both revisions: the current leg at `6d518fc`, and a second leg (a second smoke root, or
the same root with a generated manifest) patched to the framework's `craft::egui_fork::REV`. The second leg's
revision moves when PhotoCraft's craft-libs pin moves, or is read from craft-libs at a reviewed commit.

### Done when

- CI builds and tests `craft-ai-egui`'s consumer smoke at both egui revisions, each with exactly one egui family
  and one `craft-ai-core` in `cargo tree -d`.
- The README states both revisions and when the second one is bumped.

*Filed from RePixel, an independent app on the Craft framework that uses `craft-ai-client` and `craft-ai-egui`.*
