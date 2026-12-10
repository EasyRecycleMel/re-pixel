# 2026-12-09 — Fine detail on PCs: two tests that failed on GitHub's runners

The pull request's gate was the first CI run of [Fine detail on PCs](2026-12-09-fine-detail-on-pcs.md). Its macOS
and Linux legs each failed one test; neither failure was in the app.

## macOS: a small Mac's download refusal is not a run's

GitHub's `macos-15` runner has 7 GB of memory. On it,
`where_fine_detail_is_refused_it_does_not_run_for_the_reason_its_download_gives` failed:

- The download was refused: "Fine detail needs a Mac with at least 16 GB of memory; this one has 7 GB."
- The status was "no model is chosen for 'upscale-fine-detail'".

The test expected every reason that refuses the download to refuse a run too. That holds only where Fine detail is
not offered on the computer at all: Linux, or a PC without the graphics card or the memory. Two reasons refuse only
the install, as they did before this branch:

- free disk, everywhere;
- a Mac's memory.

Where these stop the install, the model is never installed, so a run is not asked about them. On the owner's 16 GB
Mac and on the RTX 3070 PC the download is not refused, so the test skipped there.

The test now asks first whether the status gives the download's refusal. If it does not, the test passes only where
the room shows one of those two install-only reasons, and fails otherwise, naming the refusal and the status. Where
the status does give it, the test checks as before that a tile is refused for the same reason.

## Linux: a software card needs longer than 50 s for the first run

Since [stage 3 round 1](2026-12-09-fine-detail-8gb-card-stage-3-round-1.md), the diffusion tests run wherever Burn's
card answers. On GitHub's Linux runner the card that answers is a software one, which runs on the processor; the
General model's tests run on it too. Ten of the crate's eleven tests passed there, in 110 s.

`the_runner_passes_the_shared_engine_conformance_suite` failed with "job did not finish within 1000 polls". The shared
suite gives a job a thousand polls, and the test waited 50 ms between them, so the first run had 50 s to measure its
kernels and compile its shaders. On the software card that was not enough.

The pause is now 500 ms, which allows about 8 minutes. It adds at most half a second a job on a real card: on the Mac
the test took 13 s.

## Checked

On the Mac:
- `cargo fmt --check`;
- clippy with `-D warnings` on `repixel-inference`;
- both tests. The first skipped, since this Mac meets the requirements. The second passed in 13 s.

The 7 GB Mac and the software card run only on GitHub's runners, through the pull request's gate.
