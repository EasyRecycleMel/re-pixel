# Roadmap

Each phase delivers working functionality with tests and documentation. Nothing is listed as done until it runs.

| Phase | Scope | State |
|---|---|---|
| 0 | Ecosystem audit, dependency selection, compatibility proof, documentation | ✅ done (2026-11-24) |
| 1 | Workspace, crate boundaries, framework window, engine and command registry, CLI, gate | 🟡 done except settings, menu bar, keymap, fonts pin, i18n catalog, CI workflows |
| 2 | Image workspace: import (JPEG, PNG) through craft codecs, queue, viewport (zoom, pan, fit, actual size), comparison modes, source-preserving export | 🟡 done except the comparison viewport and export commands, which need a result (Phase 3) |
| 3 | Local AI inference: an upstream `image.upscale` runner, first Real-ESRGAN model, CPU then one accelerated backend, shared model install, progress and errors | ⬜ blocked upstream ([docs/model-integration.md](docs/model-integration.md)) |
| 4 | Tiled inference, memory budgets, previews, custom sizes, batch, export settings | ⬜ |
| 5 | More models one at a time (Real-ESRGAN variants, SwinIR, HAT, SPAN), denoise, deblur, JPEG artifact removal, face restoration | ⬜ |
| 6 | CLI parity, MCP with filesystem roots, agent permissions, gateway compatibility | ⬜ |
| 7 | Release: cross-platform builds, installers, benchmarks, accessibility and security review, audits | ⬜ |
| 8 | Generative restoration, more backends, HDR, RAW, very large images, launcher | ⬜ |

Out of scope for the first release: video, frame interpolation, layers and general editing, text-to-image,
cloud-only processing, accounts and subscriptions.
