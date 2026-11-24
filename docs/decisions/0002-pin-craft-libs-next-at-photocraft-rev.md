# 0002 Pin craft-libs `next` at PhotoCraft's revision

Date: 2026-11-24. Status: accepted.

## Context

The `craft` facade exists only on craft-libs `next`, which gains hundreds of commits a day. Shared rule 10 asks for
one craft-libs `rev` merged on `main`. craft-libs `main` and craft-ai-integrations patch egui to `6d518fc`; the
framework is built with `f5025284`.

## Decision

All craft-libs dependencies use `5c5e0d52c387c0a4ae2908a07e476d7584f60362`, PhotoCraft's pin, and the egui family
is patched to `craft::egui_fork::REV` (`f5025284…`), checked by `cargo xtask egui-fork`. This departs from rule 10
(not a `main` revision) for the reason above; it ends when the framework reaches `main`.

## Consequences

- RePixel builds what PhotoCraft's CI already builds, and bumps with PhotoCraft.
- craft-ai-egui is compiled against an egui revision it is not reviewed against upstream; the smoke test in
  `crates/ui-egui/tests/it/ai_widgets.rs` guards it.
