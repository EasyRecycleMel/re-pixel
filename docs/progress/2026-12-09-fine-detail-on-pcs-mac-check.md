# 2026-12-09 — Fine detail on PCs: the Mac's check, and a test that raced the free disk

The Mac's check of [Fine detail on PCs](2026-12-09-fine-detail-on-pcs.md) and
[a card whose memory cannot be read](2026-12-09-fine-detail-unread-card.md), on a MacBook Air (Apple M4, 16 GB).

## The test that failed on the Mac

`cargo xtask ci` stopped in the inference crate's tests, at
`a_graphics_card_is_accepted_at_the_persons_risk_only_where_its_memory_cannot_be_read`. Where there is nothing to
accept (here, a Mac), the test read the fine-detail model's `Room` before and after the refused acceptance and
compared the two whole. A `Room` holds the free disk, read live, and other tests write files meanwhile: on the Mac it
moved by 4 KB between the two reads (13,439,066,112 and 13,439,070,208 bytes), and the test failed. On the PC it had
passed.

The test now compares every field of the two but the free disk. It still fails if a refused acceptance changes what
the room reports: the card, its memory, `unread_card` or the refusal.

## Results

With that change, on the Mac:
- `cargo xtask ci`: all 6 steps passed (fmt, clippy, test, xtask-test, egui-fork, layers), 255 tests, none failed.
- With the model files in `models/cache`, the diffusion crate's real-model test ran in that check:
  `the_real_model_matches_the_publishers_pipeline`, Candle and Burn, passed at the Mac's 42 dB bar (the crate's
  tests took 519 s). Fine detail on a Mac is unchanged by the PC work.

Not checked on the Mac: the PC's card-memory reading, the unread-card box and `--accept-unread-card`, which exist only
on Windows; the PC's own runs cover those, and on its card only the refusal of the flag could be seen.
