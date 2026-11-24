# 0001 Native Rust on the shared Craft framework

Date: 2026-11-24. Status: accepted.

## Context

RePixel is meant to sit alongside the Craft apps and possibly move into storytold later. PhotoCraft and the newer
Craft apps are native Rust on egui through the shared `craft` framework (craft-libs), not ArtCraft's
Tauri/TypeScript stack.

## Decision

RePixel is a Cargo workspace of `repixel-*` crates in Rust 2024 that uses the `craft` facade for its window,
components, theme and translation, with PhotoCraft's workspace conventions (lints, formatting, toolchain, xtask
gate). No webview, JavaScript, Python or local HTTP backend at run time.

## Consequences

- RePixel inherits the framework's accessibility, focus and theming, and its compile cost (the framework is the
  bulk of a clean build).
- The UI is written against framework components and tokens, not raw egui styling.
- The framework is on craft-libs `next`, so RePixel tracks a moving branch ([0002](0002-pin-craft-libs-next-at-photocraft-rev.md)).
