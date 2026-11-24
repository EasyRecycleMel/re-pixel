# Dependency inventory

Every direct dependency, what it is for and its status. Revisions are in [dependency-compatibility.md](dependency-compatibility.md).
Status: **in use** (built and exercised by a test), **planned** (needed by a roadmap phase, verified to exist at
the pin, not yet added), **future** (later phases or optional), **unavailable** (needed but does not exist upstream).

## Shared Craft dependencies

| Package | Repository (path) | Licence | Features | Responsibility in RePixel | Direct? | Status |
|---|---|---|---|---|---|---|
| `craft` | craft-libs (`crates/craft`, branch `next`) | MIT OR Apache-2.0 | `ui-app` | Framework facade: shell, components, runtime, theme, i18n, host | direct (ui-egui), xtask | **in use** |
| `craft-ui` and `craft-ui-*` | craft-libs (`next`) | MIT OR Apache-2.0 | via facade | Window shell, widgets, panels | transitive | **in use** |
| `craft-i18n` | craft-libs | MIT OR Apache-2.0 | via facade | Interface text (English as key) | transitive (`craft::i18n`) | **in use** (English only until `repixel.tsv` exists in craft-i18n) |
| `craft-theme`, `craft-behavior`, `craft-host` | craft-libs | MIT OR Apache-2.0 | always on in facade | Tokens, behaviour cores, host services | transitive | **in use** |
| `craft-xtask` | craft-libs (`crates/xtask`) | MIT OR Apache-2.0 | — | Gate step runner | direct (xtask) | **in use** |
| `craft-ai-client` | craft-ai-integrations (`crates/app/ai-client`) | MIT OR Apache-2.0 | none yet (engines off) | Shared AI client: role resolution, jobs, consent | direct (inference) | **in use** (status only) |
| `craft-ai-core` | craft-ai-integrations (`crates/foundation/ai-core`) | MIT OR Apache-2.0 | — | Roles, capabilities, ids | direct (inference) | **in use** |
| `craft-ai-native` | craft-ai-integrations | MIT OR Apache-2.0 | — | Shared store and secret store paths | direct (inference) | **in use** |
| `craft-ai-egui` | craft-ai-integrations (`crates/app/ai-egui`) | MIT OR Apache-2.0 | — | Shared model picker, status, consent, job progress widgets | dev (smoke test) | **in use in tests**; in the UI once a runner exists |
| `craft-ai-engine` + `-rten` / `-burn` / `-candle` | craft-ai-integrations | MIT OR Apache-2.0 (candle: Apache-2.0) | client features `rten`, `burn`, `candle` | Local inference | via client features | **planned**: no upscaling runner exists ([model-integration.md](model-integration.md)) |
| `craft-image-codecs` | craft-libs | MIT OR Apache-2.0 | facade `image-codecs` | Signature detection, header probes, decode with EXIF orientation, encode | facade (image-io) | **in use** |
| `craft-cms` | craft-libs | MIT OR Apache-2.0 | facade `cms` | Embedded ICC profiles to sRGB for display; sRGB profile in exports | facade (image-io) | **in use** |
| `craft-atomic` | craft-libs | MIT OR Apache-2.0 | facade `atomic` | Exclusive-create export writes | facade (image-io) | **in use** |
| `craft-dialogs` | craft-libs | MIT OR Apache-2.0 | facade `dialogs` | Native Open dialogs through the host's file service | facade (ui-egui) | **in use** |
| `craft-ui-canvas` (`Canvas`, `RasterDisplay`, `HandTool`, `ViewCommands`) | craft-libs | MIT OR Apache-2.0 | via facade `ui` | Viewport: zoom, pan, fit, 100%, large-image textures | transitive | **in use** |
| `craft-host` (`JobQueue`, `ThreadJobs`, `Host`) | craft-libs | MIT OR Apache-2.0 | always on | Background decoding, host services | transitive | **in use** |
| `craft-metadata` | craft-libs | MIT OR Apache-2.0 | facade `metadata` | Metadata preservation in exports (Phase 4) | — | **planned** (orientation already comes from the codecs) |
| `craft-settings`, `craft-keymap`, `craft-menu` | craft-libs | MIT OR Apache-2.0 | facade `settings`, `keymap`, `menu` | Preferences, shortcuts, menu bar (Phase 1–2) | — | **planned** |
| `craft-mcp-server`, `craft-control`, `craft-ai-agents` | craft-libs / craft-ai-integrations | MIT OR Apache-2.0 | — | `repixel-cli mcp`, launcher agents (Phase 6) | — | **future** |
| `craft-gpu`, `craft-texture` | craft-libs | MIT OR Apache-2.0 | — | Viewport textures, large-image pyramids (Phase 2/4) | — | **future** (evaluate against `craft-imaging`) |
| `craft-update`, `craft-suite-account` | craft-libs | MIT OR Apache-2.0 | — | Updates; never required for local processing | — | **future** |
| `craft-testkit`, `craft-media-testkit` | craft-libs | MIT OR Apache-2.0 | — | Test fixtures | — | **future** (with `repixel-testkit`) |
| Shared tiled image inference | — | — | — | Overlapping tiles and reconstruction for image-to-image models | — | **unavailable**: crate-private copies in `craft-ai-engine-rten` (`matte/plane.rs`) and LightCraft; candidate for upstream extraction |
| Upscaling runner (Real-ESRGAN / SRVGG) | — | — | — | `image.upscale` | — | **unavailable**: see [model-integration.md](model-integration.md) |

Fonts come from storytold/craft-fonts through `CRAFT_FONTS_DIR` at build time (not a Cargo dependency); RePixel
uses the framework's default faces and has no font pin yet.

## Third-party crates (direct)

| Crate | Licence | Used by | Why |
|---|---|---|---|
| `serde` (+derive) | MIT OR Apache-2.0 | core, engine | Typed JSON for commands and outcomes |
| `serde_json` | MIT OR Apache-2.0 | engine, CLI, xtask | Command JSON, `cargo metadata` |
| `thiserror` | MIT OR Apache-2.0 | core, engine, inference | Error types |
| `clap` (derive) | MIT OR Apache-2.0 | CLI | Arguments |
| `proptest` (dev) | MIT OR Apache-2.0 | core | Property tests for overflow and validation |
| `tempfile` (dev) | MIT OR Apache-2.0 | image-io, engine, inference, CLI, UI tests | Isolated stores and generated fixtures |
| `raw-window-handle` 0.6 | MIT OR Apache-2.0 OR Zlib | ui-egui | Names the "no parent window" type craft-dialogs' `pump` takes (already in the graph through craft-dialogs) |

The licence policy for the whole graph is `deny.toml` (the Craft allowlist). `cargo deny check licenses` has not
been run in this environment (cargo-deny is not installed here); run it before a release.
