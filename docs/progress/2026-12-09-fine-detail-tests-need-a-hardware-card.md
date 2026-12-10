# 2026-12-09 — Fine detail on PCs: the model's tests need a hardware graphics card

After [the two fixes for GitHub's runners](2026-12-09-fine-detail-tests-on-github-runners.md), the gate's macOS and
Linux legs passed. The Windows leg then failed five of the diffusion crate's eleven tests at once, after about a
minute.

## What happened

GitHub's Windows runner has a software graphics card, which runs on the processor. Burn's card answered the crate's
small probe (`graphics_card_answers`), so the model's tests ran on it, five at a time. Then the card failed under all
five together:

- "The bytes were never written", each test reading the transformer's result back;
- reported as "The graphics card stopped while running the model".

On the RTX 3070 the same tests pass.

The app never runs Fine detail on such a card. wgpu reports a software card as a processor, cubecl then gives it no
physical device, and `graphics_card()` returns `None` for it. On a PC that is refused as "no graphics card answered",
before anything downloads. Linux is not offered Fine detail at all.

## The change

The tests' `gpu()` now asks what the app asks: `graphics_card()` must name a hardware card, and that card must answer.

- **Where the tests run:** on a Mac and on a PC with a real card. On the Mac three of them ran and passed (18.6 s),
  with no skip.
- **Where they skip:** on the software cards of GitHub's Linux and Windows runners, saying "no hardware graphics card
  answered".
- **What GitHub's checks lose:** they no longer run the model on Linux or Windows. That is no less than on `main`,
  where these tests skipped everywhere off the Mac. The PC's f32 route is still tested on PCs with a real card, as on
  the RTX 3070.

The conformance test's pause goes back to 50 ms. It was raised to 500 ms only for the Linux runner's software card,
which these tests now skip.

Checked on the Mac:
- `cargo fmt --check`;
- clippy with `-D warnings` on `repixel-upscale-diffusion`;
- `the_runner_passes_the_shared_engine_conformance_suite`,
  `the_tile_size_sets_the_scale_and_other_tiles_and_strengths_are_refused` and
  `taking_turns_with_the_vae_draws_the_same_tiles`, which passed on the card.
