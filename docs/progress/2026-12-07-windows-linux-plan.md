# 2026-12-07 — A plan for Windows and Linux

People ask for more than the Mac disk image, and the owner wants Windows and Linux before video.
[design/windows-linux.md](../design/windows-linux.md) is the plan:
- **Windows:** an MSI installer and a portable zip, for x64 and ARM.
- **Linux:** `.deb`, `.rpm` and `.tar.gz`.
- **Models:** General, Web photo and Faces on the graphics card once measured there.
- **Fine detail:** Mac only at first, said before any download.

## Changed

- New plan, [design/windows-linux.md](../design/windows-linux.md), covering:
  - what already works off the Mac, and the few Mac-only places in the code;
  - the Windows build, installer and signing;
  - the Linux packages, and what the computer needs;
  - graphics cards;
  - CI and releases through the shared Craft workflows;
  - eight steps, the risks, and six decisions for the owner.
- [ROADMAP.md](../../ROADMAP.md): phase 7 points to it.

## Checked

- The Mac-only code, by reading the sources: memory, Fine detail, the preferred route and device names, the
  runners' card makers, packaging.
- Where the shared AI layer keeps models on each system (its `paths.rs`, at the pinned revision).
- The shared release workflow's contract: the packaging scripts it calls, WiX 5.0.2 and nfpm, and signing required
  on its release branch.
- How LightCraft (MIT OR Apache-2.0) packages for Windows and Linux. It was read to learn the approach; nothing was
  copied.
- WiX's maintenance fee (from v6) and Microsoft's Artifact Signing terms, from their public pages.

## Not done

- Nothing is built or compiled for Windows or Linux. Step 1 needs the two Rust targets downloaded.
- No decision is taken yet.
