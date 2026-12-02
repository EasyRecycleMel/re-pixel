# 2026-12-02 — Mac app and disk image

The owner plans to open-source RePixel and wants people to download it as they download the Craft apps.

## Changed

- `packaging/macos/package.sh`: a release build of `repixel` for this Mac's processor, wrapped as `RePixel.app`
  (bundle id `io.github.juansebsol.repixel`, version from the workspace) and put in
  `target/dist/RePixel-<version>-<arch>.dmg` beside a link to Applications. Signed ad hoc, which needs no Apple
  account; `REPIXEL_SIGN_IDENTITY` signs with a Developer ID certificate instead (hardened runtime, time stamp),
  ready for notarising, which the script does not do. The image is made with `diskutil image` where macOS has it
  (`hdiutil create` is deprecated there) and with `hdiutil` on older systems.
- README: a short Download section and the packaging command; the command in docs/development.md.

## Checked

- First release build about 7 minutes on an M4; the image is 35 MB, the app 105 MB.
- The signature verifies inside the mounted image; the image mounts as "RePixel" with the app and the Applications
  link. Opened from the mounted image (with settings in memory and an empty AI folder), the window shows as usual.
- Gatekeeper (`spctl`) rejects the ad hoc signature, as expected: someone who downloads it confirms it once with
  Open Anyway.

## Not done

- No app icon (the system's generic one shows).
- Apple silicon only when built on Apple silicon; no universal (Intel) build.
- Not notarised; no release workflow (a CI change goes in its own change).
- The trademark check for the name (docs/feature-names.md) is still open and comes before a public release.
