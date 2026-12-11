# Packaging

How RePixel becomes something people download. There's one folder per system, and each script builds the release
programs and writes its packages to `dist/release/` (or `$DIST`), the folder the Craft suite's shared release
workflow collects. The app's code is the same on every system; only what is here differs.

| System | Folder | Run on | Makes |
|---|---|---|---|
| macOS (Apple silicon) | [macos/](macos/) | a Mac | `RePixel.app` and `RePixel-<version>-<arch>.dmg` |
| Windows (x64, ARM64) | [windows/](windows/) | Windows, or GitHub's Windows runners ([package-windows.yml](../.github/workflows/package-windows.yml)) | `RePixel-<version>-windows-<arch>.msi` and `…-portable.zip` |
| Linux | `linux/`, not yet | | `.deb`, `.rpm`, `.tar.gz` ([plan](../docs/design/windows-linux.md)) |

## macOS

`packaging/macos/package.sh` builds for this Mac's processor. It signs ad hoc, or with `REPIXEL_SIGN_IDENTITY` when
there is a Developer ID certificate. Notarising is not done.

## Windows

- `packaging/windows/package.ps1 -Arch x64|arm64` builds `repixel.exe` and `repixel-cli.exe` with the C runtime
  inside them. It then makes the MSI from `repixel.wxs` (WiX 5.0.2, the version the Craft apps use) and zips a
  portable copy.
- The MSI installs for the current user, with no administrator prompt, into `%LOCALAPPDATA%\Programs\RePixel`. It adds
  a Start menu shortcut and an entry in Settings › Apps. Uninstalling leaves the downloaded models, which live in the
  shared Craft AI folder.
- `packaging/windows/test-install.ps1 -Msi <file>` installs an MSI silently, runs the installed `repixel-cli`, and
  uninstalls it. CI runs it on every installer it builds.
- **Signing:** builds are unsigned until a code-signing certificate or Microsoft's signing service is set up. People
  then confirm the installer once: More info › Run anyway. When the shared Craft signing action provides
  `CRAFT_SIGN_SCRIPT`, the script signs with it.
- The icon inside `repixel.exe` comes from [apps/repixel/build.rs](../apps/repixel/build.rs), and the icon file from
  `cargo xtask ico`.

The installers are previews: built and test-installed on GitHub's Windows machines, and run on one PC with a
graphics card, an NVIDIA RTX 3070, where every model ran, Fine detail included
([docs/hardware-support.md](../docs/hardware-support.md)). The ARM64 build has not run on ARM hardware yet.

## Releasing

1. Set the new version in `[workspace.package]` in `Cargo.toml` (a build updates `Cargo.lock`), add a progress note,
   and push to `main`.
2. Tag that commit and push the tag:

   ```bash
   git tag v<version> && git push origin v<version>
   ```

   GitHub then builds both Windows installers and test-installs them
   ([package-windows.yml](../.github/workflows/package-windows.yml)). It puts them in a draft release, "RePixel
   v<version>", with GitHub's generated notes and `SHA256SUMS.txt` for the Windows files. This takes about 40 minutes.
   If the tag does not match the version in `Cargo.toml`, the run fails before the draft.
3. Meanwhile, build the disk image on the Mac: `packaging/macos/package.sh` writes
   `dist/release/RePixel-<version>-arm64.dmg`.
4. When the draft is there, add the disk image and your notes, and publish:

   ```bash
   gh release upload v<version> dist/release/RePixel-<version>-arm64.dmg && gh release edit v<version> --notes-file <notes> --draft=false
   ```

`SHA256SUMS.txt` covers the files GitHub built; the disk image is not in it. The run never changes a release that is
already published. A draft that is still unpublished is updated when the run is repeated, and the disk image added to it
is kept.
