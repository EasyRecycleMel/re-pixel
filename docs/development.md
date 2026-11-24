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
```

The first build compiles the Craft framework and takes several minutes; later builds are incremental.

## Settings

Settings live in `config.toml` (craft-settings), next to `windows.toml` (window placement):
`~/Library/Application Support/repixel/` on macOS, `%APPDATA%\repixel\` on Windows, `~/.config/repixel/` on Linux.
`REPIXEL_CONFIG_DIR=/some/folder` uses another folder; set and empty (`REPIXEL_CONFIG_DIR=`) keeps settings in
memory only, which is what to use for experiments and automated runs.

## Before a change

- Read `AGENTS.md` (shared Craft rules first, then this repository's section).
- Add a fragment to `docs/progress/` describing the change; never edit an old fragment.
- Interface text goes through `Tr::t` with English as the key.
- A new command is registered in `repixel-engine` in the same change that implements it.
