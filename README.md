# RePixel

*Beyond resolution.*

RePixel is an open-source desktop application for AI image upscaling, enhancement and restoration, written in
Rust. It runs locally: no account, no subscription, no cloud requirement, and no Python or JavaScript at run time.

RePixel is built on the shared libraries of the Craft apps (the `craft` framework from
[storytold/craft-libs](https://github.com/storytold/craft-libs) and the AI layer from
[storytold/craft-ai-integrations](https://github.com/storytold/craft-ai-integrations)). It is an independent
project and **not** an official Storytold or ArtCraft product.

## Status

Early development. What works today:

- The desktop window (options bar, enhancement panel, status bar) on the Craft framework.
- The application engine and its command registry, shared by the desktop app and `repixel-cli`.
- Output-size planning that keeps the model's native scale apart from conventional resampling.
- Reporting whether AI upscaling can run, from the shared Craft AI client.

What does **not** work yet: opening images, the comparison viewport, and AI upscaling itself. No Craft AI engine
has an upscaling model yet; RePixel says so instead of pretending. See [ROADMAP.md](ROADMAP.md) and
[docs/model-integration.md](docs/model-integration.md).

## Build

```bash
cargo run -p repixel                  # desktop app
cargo run -p repixel-cli -- commands  # command-line companion
cargo xtask ci                        # checks
```

Requirements and details: [docs/development.md](docs/development.md).

## Documentation

- [Architecture](docs/architecture.md) · [Craft integration](docs/craft-integration.md)
- [Dependency inventory](docs/dependency-inventory.md) · [Compatibility](docs/dependency-compatibility.md)
- [Model licensing](docs/model-licensing.md) · [Model support](docs/model-support.md) · [Hardware](docs/hardware-support.md)
- [Automation](docs/automation.md) · [Decisions](docs/decisions/README.md) · [Progress](docs/progress/README.md)

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. Model weights are not
part of this repository and come with their own licences ([docs/model-licensing.md](docs/model-licensing.md)).
