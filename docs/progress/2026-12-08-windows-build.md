# 2026-12-08 — Windows build and installer

The owner approved a plan for the Windows port, steps 1–4 of [design/windows-linux.md](../design/windows-linux.md),
on a branch of its own, `windows-port`. With it they took the plan's recommendations:
- unsigned for now;
- installed for the current user only;
- a plain MSI;
- x64 and ARM64.

## Changed

- **Packaging, one folder per system** ([packaging/README.md](../../packaging/README.md)):
  - `packaging/windows/package.ps1` builds `repixel.exe` and `repixel-cli.exe` with the C runtime inside them. It
    makes the MSI from `repixel.wxs` (WiX 5.0.2) and a portable zip.
  - `test-install.ps1` installs an MSI silently, runs the installed CLI, and uninstalls.
  - Every system's packages now go to `dist/release/`, the folder the suite's shared release collects. The macOS
    script moved there from `target/dist/`.
- **The Mac-only spots:**
  - `room::total_memory` reads memory through `sysinfo` (MIT) on every system, instead of macOS's `sysctl`. On a
    Mac it reads the same `hw.memsize`.
  - Off the Mac, Fine detail is refused before anything downloads, in the download window and the CLI, with a test.
  - Release builds of the app open no console window on Windows.
  - `apps/repixel/build.rs` puts the icon and version details inside `repixel.exe` (`winresource`, MIT, build-time
    only).
  - `cargo xtask ico` makes `assets/app-icon/repixel.ico` from the app icon's rounded tile, 16–256 px. An xtask test
    fails when the committed `.ico` is out of date.
- **GitHub workflows:**
  - `ci.yml` runs `cargo xtask ci` on Linux, Windows and macOS through the suite's shared gate.
  - `package-windows.yml` builds the x64 and ARM64 installers with the suite's shared actions, test-installs them,
    and keeps them as downloads.

  The suite's shared release workflow would run the same `package.ps1`, but it also needs Linux packaging, so this
  workflow stands in until then (a departure from shared rule 17's "only call shared workflows").
- **Docs:** development (Windows and CI), the Windows/Linux plan (status, decisions 1, 2, 3 and 5), hardware
  support, README's build list, ATTRIBUTION (the `.ico`), `.gitattributes` (`*.ico binary`).

## Checked

- **On the Mac:** `cargo xtask ci`.
- **Clippy for `x86_64-pc-windows-msvc`** reaches the crates below the AI client (core, image-io, tiling, faces and
  the three upscalers), and they pass. The rest stops at `ring`, which needs Microsoft's C headers.
- **The `.ico`:** 7 sizes, looked at at 256 and 32 px.
- **The workflows** parse as YAML; the WiX file is well-formed XML.

## Not done

- **Nothing has run on Windows yet.** The PowerShell scripts, the MSI build and the CI legs first run when the
  branch is pushed and a pull request opened.
- **No check on a real PC or in a virtual machine:** the window, the graphics card.
- **Not done:** device names that say which card, Linux packages, signing, a release.
