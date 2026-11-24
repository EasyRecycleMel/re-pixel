# Upstream proposals (drafts)

Drafts of issues and one PR comment for storytold repositories, written 2026-11-24. **Nothing here has been
posted.** Posting is the repository owner's decision; each draft is the exact body to paste or pass to
`gh … --body-file`.

Before drafting, open and closed issues and PRs in each target repository were searched for the same work (shared
agent rule 5). Facts cite paths at craft-ai-integrations `a822ad5b` and craft-libs `5c5e0d52`; recheck them if a
draft waits long.

RePixel's repository is private, so no draft links to it; the evidence is written into each body. If the
repository becomes public before posting, links can be added.

## The drafts

| # | Where | Title | Why |
|---|---|---|---|
| 01 | storytold/craft-ai-integrations, issue (intake format) | Real-ESRGAN General v3 for Upscale image (built in) | No engine runs `image.upscale`. Made with the repository's own intake tool (`tools/intake/propose.py`); `check` passes at the suggestion and implementation stages. Source: [01-realesrgan-proposal.json](01-realesrgan-proposal.json). |
| 02 | storytold/craft-ai-integrations, issue (feature form) | Native runners: return image results larger than the inline limit as a file handle | Results are inline only (32 MiB); a 4× upscale exceeds it. `Payload::handle` exists, but `RunContext` gives runners nowhere to write. |
| 03 | storytold/craft-ai-integrations, issue (feature form) | A shared overlapped-tiling helper for image-to-image runners | Four copies of tiling exist (rten matte, Burn InSPyReNet, LaMa #211, LightCraft #3493); upscaling would be the fifth. |
| 04 | storytold/craft-ai-integrations, issue (feature form) | consumer-smoke: also check craft-ai-egui at the framework's egui revision | Framework apps compile `craft-ai-egui` at egui `f5025284`, which this repository does not check. RePixel's smoke test shows it works today. |
| 05 | storytold/craft-libs, issue | A before/after comparison view on the canvas | LightCraft has an app-local one (six modes); craft-imaging has its own momentary Before; RePixel needs one over two rasters of different sizes. |
| 06 | storytold/lightcraft#3493, PR comment | — | Asks the author and maintainers whether the Real-ESRGAN runner could move into craft-ai-integrations once the PR lands. Offers help; claims nothing. |

## Order

1. Post 01, 02 and 03 (02 and 03 are prerequisites the proposal in 01 mentions; cross-link them after posting).
2. Put the three issue links into 06 in place of `[links to add after posting]`, then post 06.
3. 04 and 05 are independent; post whenever.

None of the issues claims the work. Under craft-contrib's claims standard, implementing any of them later starts
with a claim comment on that issue, and only if nobody else holds a live claim.

## Commands

Run from the repository root after reviewing each file. They post under your GitHub account.

```bash
gh issue create -R storytold/craft-ai-integrations --title "Real-ESRGAN General v3 for Upscale image (built in)" --body-file docs/upstream/01-craft-ai-integrations-realesrgan-upscale.md
```

```bash
gh issue create -R storytold/craft-ai-integrations --title "Native runners: return image results larger than the inline limit as a file handle" --body-file docs/upstream/02-craft-ai-integrations-large-image-results.md
```

```bash
gh issue create -R storytold/craft-ai-integrations --title "A shared overlapped-tiling helper for image-to-image runners" --body-file docs/upstream/03-craft-ai-integrations-shared-tiling.md
```

```bash
gh issue create -R storytold/craft-ai-integrations --title "consumer-smoke: also check craft-ai-egui at the framework's egui revision" --body-file docs/upstream/04-craft-ai-integrations-consumer-smoke-framework-egui.md
```

```bash
gh issue create -R storytold/craft-libs --title "A before/after comparison view on the canvas" --body-file docs/upstream/05-craft-libs-before-after-comparison.md
```

```bash
gh pr comment 3493 -R storytold/lightcraft --body-file docs/upstream/06-lightcraft-3493-comment.md
```

craft-ai-integrations disables blank issues in its web form; `gh issue create` posts through the API, and the
bodies follow the form's sections (Problem, Proposal, Done when) so they read as if filed through it.

## Deliberately not drafted

| Idea | Why not now |
|---|---|
| A `repixel.tsv` catalog in storytold/craft-i18n | craft-i18n holds translations, not English (English is the key), and RePixel's strings will keep changing for several phases. A catalog for an independent app in Storytold's translation repository should wait until RePixel is stable or adopted. |
| Finishing the `craft-ai-core` sync | Already tracked by storytold/craft-ai-integrations#126 and `docs/CORE-SYNC.md`; RePixel adds no new information. |
| A streaming 8-bit downscale for thumbnails in craft-libs | Fifty lines in one app so far. Worth proposing once a second app needs it (decision record 0005). |
| A horizontal filmstrip (single-row `TileGrid`) | Not yet confirmed whether `TileGrid` can already do it; check its layout options first. |
| Moving the framework to craft-libs `main` | The facade's home is the maintainers' plan (craft-libs#617); RePixel follows PhotoCraft's pin. |
