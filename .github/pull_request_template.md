## What the user gains

## Issue

Fixes # / Part of #

## Change

## Tests

<!-- What ran (`cargo xtask ci`, single crates) and what did not. Never list a check that did not run as passed. -->

## Accessibility

<!-- For UI changes: keyboard path, names and roles, contrast. Otherwise "No UI change". -->

## Checklist

- [ ] State changes go through engine commands; new commands are registered with their implementation
- [ ] Interface text goes through `Tr::t`
- [ ] No `unsafe`, no new panic path, no model weights or unattributed assets
- [ ] New dependencies are on the licence allowlist (`deny.toml`)
- [ ] A fragment in `docs/progress/`
