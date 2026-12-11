# 2026-12-11 — The Windows installers go into the release draft by themselves

Until now a version tag built the Windows installers, but kept them only as downloads of the workflow run, which can
only read the repository. Releasing 0.2.1 meant downloading them to the Mac (`gh run download`) and uploading them
again with the Mac disk image (`gh release create`).

## The change

`package-windows.yml` gains a `release` job. It runs only for a `v*` tag, after both installers are built and
test-installed, and only it may write to the repository's releases (`contents: write`).

- **The shared action:** the job calls the Craft suite's `draft-release` action (craft-common-actions). It collects
  the run's `release-*` artifacts, so the two artifacts are renamed from `repixel-windows-<arch>` to
  `release-windows-<arch>`. It then creates the draft "RePixel v<version>" with GitHub's generated notes and
  `SHA256SUMS.txt`, or adds to the draft when it is there already.
- **What it leaves alone:** with `retain`, assets already on the draft (the Mac disk image) are kept. It never
  changes a published release.
- **The tag must match the version:** on a tag, each Windows job first checks that it built
  `RePixel-<tag version>-windows-<arch>.msi`. A tag that does not match `Cargo.toml` stops before the draft.
- **Release steps:** written down for the first time, in `packaging/README.md` (Releasing). The Mac disk image is
  still built on a Mac and added to the draft with `gh release upload`. Then `gh release edit --draft=false`
  publishes it.

`SHA256SUMS.txt` covers the Windows files only, since the shared action sums what the run built.

## Checked

- Here: the workflow file parses as YAML.
- The pull request runs the Windows build under the new artifact names. The release job is skipped there, since it
  is not a tag.
- The release job itself first runs at the next version tag. If it fails, the installers are still downloads of the
  run, and the release can be made the old way.
