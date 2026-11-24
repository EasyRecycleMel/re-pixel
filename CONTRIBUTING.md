# Contributing

Thank you for helping. RePixel follows the Craft engineering rules; the synchronized copy and this repository's
specifics are in [AGENTS.md](AGENTS.md), and they apply to people and agents alike.

- Search issues and PRs first; one issue per PR.
- Run `cargo xtask ci` and say in the PR what ran. Never report a check that did not run as passed.
- State changes go through engine commands; interface text goes through `Tr::t` (English as the key).
- No `unsafe`, no panics in production code, no GPL/LGPL/AGPL code or proprietary assets, no model weights in the
  repository. New dependencies must be on the licence allowlist (`deny.toml`).
- Add a fragment to `docs/progress/` for your change.
- Clean room: learn from public specifications and papers only; record the provenance of every asset and fixture
  in `ATTRIBUTION.md`.

By contributing you agree that your contribution is licensed under MIT OR Apache-2.0.
