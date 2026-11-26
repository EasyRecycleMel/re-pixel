# 0006 The face model is downloaded from its publisher, after its terms are accepted

Date: 2026-11-25. Status: accepted (the repository owner).

## Context

Every face restorer is trained on FFHQ, a collection NVIDIA licenses for non-commercial use, and none has weights
under a licence on the Craft allowlist ([model-licensing.md](../model-licensing.md#faces)). Bundling one would make
RePixel hand out copies it has no permission to give, and break the promise its own licence makes. Asking people to
fetch a file from GitHub themselves and install it was judged too much friction. The shared AI client already
downloads models whose terms must be accepted first (Meta's SAM 3) from their publishers, into the person's models
folder.

## Decision

- RePixel offers GFPGAN v1.4 as a download, from TencentARC's own GitHub release, pinned by size and SHA-256, with
  the YuNet face finder (MIT) from the OpenCV Zoo at a pinned commit.
- Before anything is fetched, the person sees each file's size, site and terms, including that GFPGAN's weights have
  no licence of their own and come from a non-commercial collection, and accepts them (a tick box in the window,
  `accept_terms` in the engine, `--accept-terms` in the CLI). The engine refuses the download otherwise.
- The checkpoint is converted to safetensors on the person's computer without executing its pickle, loaded once to
  check it, and registered with the shared client as the `restore-faces` tool. Face restoration is off until turned
  on.
- RePixel's own face code (finding, aligning, restoring, pasting back) is written from papers and model files.

## Consequences

- RePixel departs from LightCraft's rule of never downloading or linking such files. Changing back is one catalogue
  entry: the download becomes an "add your own file" install, which `models.install` already supports.
- Faces restored with these weights are for the person's own use; whether they may be used commercially is the
  person's call, and the terms say so. A licence-clean face model (trained on CC BY / CC0 photos, or SeedVR2) would
  remove that caveat and is a separate piece of work.
