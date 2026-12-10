# 2026-12-09 — Fine detail on PCs: a card whose memory cannot be read, at the person's own risk

This follows [Fine detail on PCs](2026-12-09-fine-detail-on-pcs.md), which refused a PC whose graphics card's memory
could not be read and left that choice for the owner to confirm. The owner chose: refuse it and say how much memory
is needed, and let the person go ahead at their own risk; a card whose memory is read and is too small stays refused,
with no such choice.

## What a PC is told

| The card's own memory | What happens |
|---|---|
| Read, at least 8 GB (from 7.5 GB, as before) | Offered, as before: "this PC meets these requirements" |
| Read, less than 8 GB | Refused, as before, with no way past it: "Fine detail needs a graphics card with at least 8 GB of its own memory and a PC with at least 16 GB of memory; {card} has 6 GB." |
| Cannot be read | Refused: "RePixel cannot read how much memory {card} has of its own (VRAM), and Fine detail needs at least 8 GB of it. If the card has that much, Fine detail can be installed and run anyway, at your own risk." |
| Cannot be read, accepted | Installs and runs; the download window and the CLI say the person accepted it, instead of "this PC meets these requirements" |

- **Accepting** is offered only where the unread card is all that is missing. When the PC has too little memory, or
  the disk too little room, that is said and there is nothing to accept, since accepting would not be enough.
- **In the window**, the download window shows the refusal and then a box: "My graphics card has at least 8 GB of its
  own memory; install and run Fine detail on it at my own risk". Download stays off until it is ticked; its reason
  while off is "Confirm the graphics card's memory first". A card read as too small has no box.
- **In the CLI**, `models download fine-detail` shows the refusal and how to go ahead: "if the card has at least 8 GB
  of its own memory, install and run it at your own risk with: repixel-cli models download fine-detail
  --accept-unread-card".
- **Through automation**, `models.download` takes `accept_unread_card: true`. `models.terms` reports
  `unread_card: "may_accept"` where it can be accepted and `"accepted"` once it is, and leaves it out elsewhere (a
  Mac, Linux, a card that is read).
- **Where there is nothing to accept** (a Mac, Linux, no card, a card that is read), the flag is refused before
  anything downloads, saying why. On this PC: "the model could not be installed: there is no unread graphics card to
  accept: how much memory NVIDIA GeForce RTX 3070 has of its own was read". It also applies only to Fine detail.

## How it is kept

- Accepting writes the card's name to `upscale_models/fine-detail-unread-card-accepted.txt` in the models folder,
  beside the model's files. Every check reads it: the download, the install, the model's status and the check before
  each tile.
- It counts only for the card it names. Another card, or the same card once its memory can be read, is judged
  afresh.
- Taking it back means deleting that file; there is no command for it yet.
- Only RePixel reads that file. It is not part of the shared store, so another Craft app does not see it.

## Code

- `repixel-inference`:
  - `card.rs` reads and writes the acceptance;
  - `room.rs`: `Computer` carries it, the refusal names the 8 GB, and `Room::unread_card` (`MayAccept`, `Accepted`)
    says whether it may be or was accepted;
  - `Inference::accept_unread_card` records it, and refuses where there is nothing to accept.
- `repixel-engine`: `accept_unread_card` on `models.download`, accepted before the download is queued, with a
  `ModelsChanged` event; `Needs::unread_card`.
- The window's download window: the box and the Download button. The CLI: `--accept-unread-card`, its line in the
  requirements, and the hint.
- **The Mac is unchanged:** a Mac never has an unread card, so it has no box, no hint and no field, and its sentences
  are as before.

## Tests

- **`room.rs`:** an unread card is refused with its name and the 8 GB; it may be accepted, and once accepted it is
  offered. Where the PC's memory or the disk also falls short, that is said and accepting is not offered. A card read
  as 6 GB, or as 8 GB with too little disk, is never offered at the person's risk.
- **`card.rs`:** the acceptance is kept until it is forgotten, and forgetting twice is not an error.
- **Inference integration:** a card is accepted at the person's risk only where its memory cannot be read. Where the
  room offers it, accepting turns the refusal into "accepted"; elsewhere accepting is refused and nothing changes.
  This PC takes the second branch, since its card is read. The test would fail if a card that is read could be
  accepted.

## Checks

All on the RTX 3070 PC, after the last code change:
- **`cargo xtask ci`:** all 6 steps passed (fmt, clippy `-D warnings`, the workspace's tests, xtask's tests,
  `egui-fork`, `layers`), with 255 tests passed and none failed.
- **`repixel-inference` with every model file it uses** (`REPIXEL_MODELS_REQUIRED=1`, one test at a time):
  - 21 passed, none failed, including the Fine detail install test;
  - two returned early, as in the round before: the Mac-only device-label test, and the refusal test, since this PC
    meets the requirements.
- **The CLI, for real, in an empty scratch store:** `models download fine-detail --accept-unread-card` showed the
  terms and "this PC meets these requirements", then refused with the sentence above and exit code 1. Nothing was
  downloaded or written. `--json models terms fine-detail` has no `unread_card` field here.
- **Not run again:** `repixel-upscale-diffusion`'s model tests, because this change does not touch that crate.

## Not done

- **The box has not been seen on screen:** this PC's card is read, so neither the box nor the hint can appear here.
  Their sentences and the Download button's rule are in the code and the unit tests only. The CLI's refusal where
  there is nothing to accept was run for real, above.
- **No card whose memory cannot be read has been tried.** The one driver tried, NVIDIA's, records it; this case is
  for drivers that do not.
- **There is no command to take an acceptance back**; deleting the file does.
