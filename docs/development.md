# Development

## Requirements

- Rust: `rust-toolchain.toml` pins 1.100.0 (rustup installs it on first build). Sources support 1.95+.
- Network on the first build: cargo fetches craft-libs, craft-ai-integrations and the storytold egui and winit
  forks by git.
- No Python, Node or system libraries beyond the platform's usual graphics stack.

## Commands

```bash
cargo run -p repixel                 # the desktop app
cargo run -p repixel-cli -- commands # the CLI
cargo xtask ci                       # the whole gate
cargo xtask egui-fork                # egui packages come from the framework's fork commit
cargo xtask layers                   # crate layering
cargo test -p repixel-engine         # one crate
packaging/macos/package.sh           # release build as RePixel.app and a .dmg in dist/release/
pwsh packaging/windows/package.ps1   # on Windows: the .msi and a portable .zip in dist/release/ (-Arch x64|arm64)
cargo xtask ico                      # the Windows icon, assets/app-icon/repixel.ico, from the app icon
```

The first build compiles the Craft framework and takes several minutes; later builds are incremental.

## Windows and Linux

- The code is the same on every system; packaging is per system, in [packaging/](../packaging/README.md).
- **On Windows:** Rust with the MSVC toolchain, and Visual Studio's C++ build tools with the Windows SDK (some
  dependencies have C code, and its resource compiler puts the icon inside `repixel.exe`). The installer also needs
  WiX 5: `dotnet tool install --global wix --version 5.0.2`. Release builds open no console window; debug builds keep
  one for their messages.
- **From a Mac:** `rustup target add x86_64-pc-windows-msvc` and `cargo clippy --target x86_64-pc-windows-msvc
  -p repixel-upscale-diffusion` (and the other crates below the AI client) check the Windows build of those crates.
  The rest needs Microsoft's C headers for one dependency (`ring`, through the AI client's downloads), so it is
  checked on GitHub's Windows runners.
- **CI:** [ci.yml](../.github/workflows/ci.yml) runs `cargo xtask ci` on Linux, Windows and macOS.
  [package-windows.yml](../.github/workflows/package-windows.yml) builds the Windows installers, test-installs them,
  and keeps them as downloads of the run. It runs on pull requests that touch Windows packaging, on `v*` tags, or by
  hand (Actions › Windows installers › Run workflow).

## Settings

Settings live in `config.toml` (craft-settings), next to `windows.toml` (window placement):
`~/Library/Application Support/repixel/` on macOS, `%APPDATA%\repixel\` on Windows, `~/.config/repixel/` on Linux.
`REPIXEL_CONFIG_DIR=/some/folder` uses another folder; set and empty (`REPIXEL_CONFIG_DIR=`) keeps settings in
memory only, which is what to use for experiments and automated runs.

## AI model, devices and tests

- The model is not in the repository. Tests that need it read `models/cache/` (git-ignored): the publisher's
  `realesr-general-x4v3-pth/realesr-general-x4v3.pth` and, for the cross-check, LightCraft's ONNX export in
  `realesr-general-x4v3-onnx/` (sources and SHA-256 in [model-licensing.md](model-licensing.md)). Without them those
  tests print why and pass; `REPIXEL_MODELS_DIR` points elsewhere, and `REPIXEL_MODELS_REQUIRED=1` makes a missing
  file a failure.
- `CRAFT_AI_DIR=/some/folder` moves the shared AI folder (the store and the installed models) for an isolated
  session, so experiments never touch the real shared store. `repixel-cli --ai-store FILE` does the same for one
  store file.
- Two routes run the model: Burn on the graphics card (preferred on macOS) and Candle on the processor. `repixel-cli
  models status` says which one RePixel uses. Installing the model again moves an earlier processor-route install to
  the graphics card. `REPIXEL_DEVICES=cpu`, `gpu` or `both` chooses the devices of the Candle route, for measuring
  and diagnosing ([hardware-support.md](hardware-support.md)).
- Fine detail's transformer runs on Candle (Metal) on a Mac and on Burn elsewhere, from the same 8-bit weights
  ([design/fine-detail-on-burn.md](design/fine-detail-on-burn.md)). `REPIXEL_FINE_DETAIL_ENGINE=burn` or `candle`
  picks the engine, to compare the two; the app and `repixel-cli` both read it.
- The graphics-card route measures its kernels the first time it meets a tile size in a run (autotune, a few
  seconds); the pipeline gives every tile of a picture one size, so that happens once per picture size and run.
- Dev builds compile dependencies optimised and without debug assertions (the GPU stack is about three times slower
  with them). Changing that setting rebuilds every dependency once, which takes several minutes.

## Before a change

- Read `AGENTS.md` (shared Craft rules first, then this repository's section).
- Add a fragment to `docs/progress/` describing the change; never edit an old fragment.
- Interface text goes through `Tr::t` with English as the key.
- A new command is registered in `repixel-engine` in the same change that implements it.
