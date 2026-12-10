# 2026-12-09 — Fine detail on PCs: offered where the card and the memory are enough

The last round of [stage 3](2026-12-09-fine-detail-8gb-card-stage-3-round-1.md). Fine detail is now offered on a
Windows PC whose graphics card has at least 8 GB of its own memory and which has at least 16 GB of memory. Other PCs
are refused with a sentence saying what is missing, and Linux stays refused because it has not been tested. The Mac
is unchanged. The PC is the same as before: Windows 10, NVIDIA RTX 3070 8 GB (driver 566.03), Ryzen 9 5900X, 64 GB.

## The requirements

| | Mac | Windows PC | Linux |
|---|---|---|---|
| Offered | always, as before | a graphics card with at least 8 GB of its own memory and a PC with at least 16 GB | no: "Fine detail runs on a Mac and on Windows PCs for now. On Linux it comes once it has been tested there." |
| Checked | memory and free disk at the download and install, as before | the card and the memory before the download, at the install, in the model's status and before every tile; free disk at the download and install | before the download, in the status and before every tile |
| Time shown before it runs | 40 s a tile on an Apple M4, 60 s to prepare, as before | 45 s a tile on an RTX 3070, 80 s to prepare (measured below) | — |

- **Before anything downloads**, the download window and `repixel-cli models download` / `models terms` show:
  - the card's name and its own memory;
  - the PC's memory;
  - then "this PC meets these requirements", or the refusal naming what is missing. For example: "Fine detail needs a
    graphics card with at least 8 GB of its own memory and a PC with at least 16 GB of memory; NVIDIA GeForce RTX 2060
    has 6 GB, and this PC has 8 GB of memory."
  - On this PC the CLI printed: "a graphics card with 8 GB of its own memory (NVIDIA GeForce RTX 3070 has 8 GB), and
    16 GB of memory (this PC has 64 GB)", then "this PC meets these requirements".
- **Rounding.** Windows shows a 16 GB PC a little less, so 15 GB or more visible counts as 16. 8 GB cards record
  8 GB; anything from 7.5 GB counts, in case a driver leaves out what it keeps for itself. Memory is shown in whole
  gigabytes, to the nearest.
- **A card whose memory cannot be read is refused**, saying so: nothing else shows it is enough. The PC's own memory,
  unread, refuses nothing, as before and as on a Mac. *This is a choice for the owner to confirm*: the other choice is
  to offer Fine detail when the card's memory cannot be read.

## Reading the card's memory

- **Which card:** the one Burn's work runs on. `repixel_upscale_diffusion::graphics_card()` opens Burn's default
  device, as `graphics_card_answers()` already did. From cubecl's device identity it takes the card's name and its PCI
  vendor and device ids. The ids come from the fingerprint `spirv_{vendor}_{device}` and are kept only when the
  vendor agrees with the one cubecl reports. A software adapter reports no physical card, so it counts as no card.
- **Its memory:** `HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-…}\NNNN`, the display drivers' entries.
  - The entry is the one whose `MatchingDeviceId` names those ids (`PCI\VEN_10DE&DEV_2484`, upper or lower case, with
    or without more parts).
  - Its `HardwareInformation.qwMemorySize` holds the size (REG_QWORD, or 8 bytes of REG_BINARY). The 32-bit
    `HardwareInformation.MemorySize` and WMI's `AdapterRAM` stop at 4 GB, so neither is used.
  - An entry left by an earlier card of the same make can stay, so the smallest size any matching entry records is
    taken.
  - On this PC, entry 0000 is the RTX 3070: 8,589,934,592 bytes. Entries 0001 and 0002 are virtual displays (Parsec,
    a virtual display driver) with no size and other ids, so they are ignored.
- **No `unsafe`**, through `winreg` 0.55.0 (MIT, on the allowlist). It is a Windows-only dependency of
  `repixel-inference`, already in the graph through craft-libs' `craft-update`, so `Cargo.lock` only gains the edge.
  The card is read once per run; reading it opens the card, once.
- **Why not the shared probe:** craft-ai-integrations' system probe reads a card's memory only through `nvidia-smi`,
  so only for NVIDIA. RePixel's reader works for any maker whose driver records the value. AMD's and Intel's drivers
  are meant to record it too, but only NVIDIA's has been read here.

## Code

- `crates/inference/src/card.rs` (new): the card and the registry reader. `room.rs`: `System` (Mac, Windows, other)
  and `Computer` (memory and card) replace the `mac: bool`. It also has the PC checks and `Room`'s new `card_memory`
  and `card_here`. The status, the run gate, the install and the download all ask through `Computer::this_one()`.
- The engine's `Needs` carries the card (`card_memory`, `card`, `card_memory_here`, left out of JSON when absent, as on
  a Mac). The download window and the CLI show it.
- On PCs:
  - the device label is "graphics card" (it was "Metal GPU" everywhere);
  - the time is "typical on an RTX 3070", at 45 s a tile and 80 s to prepare;
  - the model list says "Draws new detail; slow, needs an 8 GB graphics card and 16 GB of memory";
  - the install's sentence says "a graphics card" (it said "a Mac's graphics card");
  - the CLI's help, the engine's command summary, the core model's description and the tool's route note name both
    systems.
- **The Mac:** every Mac sentence, figure and label is byte for byte as before. Each is chosen with
  `cfg!(target_os = "macos")`, or comes from the Mac branch of the same code. On a Mac the card is never opened for
  these checks, and the install checks memory and disk as before.

## Tests

- **`card.rs`:** the right entry is found among several makers' entries, upper and lower case and virtual displays.
  A card with no entry gets no figure, the smaller of two entries for one make wins, and ids are compared whole.
- **`room.rs`:**
  - the Mac test keeps its assertions, and its "off the Mac" case is now Linux;
  - a new test covers the PC: a 16 GB PC as Windows shows it with an 8 GB card is offered; a small card, a small PC
    and both are refused, and the sentence names only what is missing; no card, or a card whose memory cannot be read,
    is refused; the disk is still checked.
- **Inference integration tests:**
  - Round 1's "off the Mac, Fine detail does not run for the reason its download is refused" became "where Fine
    detail is refused, it does not run, for the reason its download gives". It skips where the computer meets the
    requirements, as this PC does.
  - The install test ("installs in 8 bits and only its own original goes") ran only on a Mac. It now runs wherever
    the requirements are met, and ran here.
- **Window tests:** two of them expected the Mac's sentences on every system. On Windows they now expect the PC's
  sentences: the card line, the memory line and "on an RTX 3070". The behaviour checked is the same, the window
  showing what the model needs and how long it takes before anything starts, and the Mac's assertions are unchanged
  (rule 31: not weakened).

## The download on Windows

`repixel-cli models download fine-detail` (debug build; the dependencies are built optimised), with `CRAFT_AI_DIR` on
a scratch folder. It printed the terms and the requirements first, then:

| Step | Time | The folder |
|---|---|---|
| Fetching 8.1 GB from Hugging Face (about 26 MB/s here) | about 5 min | grows to 8.1 GB |
| Converting the transformer to 8 bits | 91 s | **12.34 GB at most**, with the original, the VAE and the 8-bit file |
| Checking the 8-bit file, loading it once, deleting the original | about 10 s | 4.41 GB |

- The whole job took 6.9 minutes and ended with exit code 0: "installed Kandinsky ImageSR 2.0, by Kandinsky Lab".
- The download said it needs about 12.9 GB free: what it writes, 12.37 GB, plus a 0.5 GB margin. It used 12.34 GB at
  most.
- The folder keeps the 8-bit file (4,243,530,488 bytes, checked against its SHA-256 at the install), the VAE and the
  configuration. The 7.9 GB original is gone.

## Real use (release build)

The installed scratch store; `samples/sample-compressed.jpg` (1067 × 1600). "Dedicated" and "shared" are the
process's own card memory (Windows' GPU process memory counters, every 250 ms).

| | Window, 2×, all tiles | CLI, 4×, 512-px crop (face) | CLI, 2×, the whole picture |
|---|---|---|---|
| Tiles | 16 of 16 | 9 of 9 | 16 of 16 |
| First tile | 123.8 s | 124.4 s | 80.4 s |
| Every other tile | 44.1–47.2 s | 46.5–47.5 s | 43.0–43.4 s |
| Whole run | 13.4 min from Enhance | 8.4 min | 12.2 min |
| Dedicated / shared, first tile, peak | 7.14 / 0.54 GB | 7.02 / 0.37 GB | 6.99 / 0.37 GB |
| Dedicated / shared, later tiles, peak | 5.45 / 0.20 GB | 5.28 / 0.06 GB | 5.26 / 0.06 GB |
| The whole card (`nvidia-smi`), peak | 7.80 of 8 GB | 7.77 of 8 GB | 7.78 of 8 GB |
| The PC's memory (working set), peak | 5.1 GB | 4.8 GB | — |

- **The window stayed open** through the whole run and afterwards, responding, with nothing on stderr. It closed
  normally (exit code 0).
- **Stop:** the same window ran Enhance again, and Stop was pressed in four tiles in a row. The card went from 100%
  to idle 10–15 s after each tile began, against 45 s for a whole tile, and no tile finished. The window stayed open
  and responding.
- **The first tile** loads the model and prepares its kernels. It took 124 s the first time each program ran it here,
  and 80 s in a later CLI run, perhaps because the driver keeps compiled shaders. The estimate uses 80 s. Before the
  first tile, Windows and other programs held about 0.8 GB of the card, so the first tile took the card above 7.5 GB
  twice, for about 1.5 s in all. That is why the README says to close games and other heavy programs first.
- **Task Manager's figure:** Windows counts a process's card memory in its private bytes, so the CLI showed
  10–11.8 GB private while its working set, what it held of the PC's memory, stayed at 4.4–4.8 GB.

### The pictures

- **The window's own result was not exported**, so it was not compared. The CLI's 2× run on the same picture used
  the same model, the same strength (4) and the same settings, and cut the same 16 tiles. It is compared here,
  shrunk back to 1067 × 1600, against `samples/sample-original.jpg`. The input itself scores 25.78 dB against the
  original.

| Result | Against the original | Mean R, G, B minus the original's | Looks |
|---|---|---|---|
| 2×, whole picture | 24.40 dB | −4.7, −1.2, +1.3 | sharp and clean; a believable face that is not quite hers |
| 4×, 512-px crop of the face | 25.99 dB (the crop as input: 25.59) | −4.6, −1.6, −1.6 | the JPEG blocks gone; eyes, lips and strands of hair drawn sharp; smooth skin |

- **No seams, no black or garbage tiles.** No row or column steps more than twice its neighbours. No 16-px block is
  dark where the input is not. Four blocks of the 2× result differ from the input by more than 24 levels, all on
  sharp edges.
- **It draws; it does not recover.** At 2×:
  - the freckles of the original are gone (the compressed input no longer has them);
  - the eyes come out a lighter brown;
  - the hat's braided straw becomes neat coiled rows.

  This is the model, not the PC: the f32 tests on this card match the publisher's pipeline within 40.7–43.8 dB, as
  before. Keep "New detail" low where faithfulness matters.
- **Slightly less red** than the original in both, by about 4.6 levels.

## Checks

All on this PC, after the last code change:
- **`cargo xtask ci`:** all 6 steps passed (fmt, clippy `-D warnings`, the workspace's tests, xtask's tests,
  `egui-fork`, `layers`). There were 252 passed and none failed or ignored. Tests whose model files are missing from
  `models/cache` returned early, as they do without `REPIXEL_MODELS_REQUIRED`.
- **`repixel-inference` with every model file it uses:**
  - setup: `REPIXEL_MODELS_REQUIRED=1`, and `REPIXEL_MODELS_DIR` on a scratch folder holding General's, Web photo's,
    the face model's and Fine detail's files, the last from `models/cache`; one test at a time;
  - result: 18 passed, none failed. The Fine detail install test ran here for the first time off a Mac.
  - Two returned early, with reasons: the Mac-only device-label test (it says "no graphics card answers here"; the
    message predates this change), and the refusal test, since this PC meets the requirements.
- **`repixel-upscale-diffusion` with Fine detail's files and `REPIXEL_MODELS_REQUIRED=1`:** 11 passed, none failed.
  - The real-model test's Burn half gave 43.76 (×4, strength 4), 43.40 (×2), 41.90 (×1) and 40.73 dB (×4, strength
    8) from the publisher's pipeline, against its f32 bar of 40 dB, the same as in round 1.
  - The Candle half returned early: Candle reaches a graphics card only on a Mac.
- **Which build ran what:** the real-use runs used the release build from before the prepare time was raised from a
  placeholder 35 s to 80 s, so their estimates said 35 s. Nothing else in that build differs from this change.

## Noticed, not changed

- **The estimate's tile count at 2×:** the CLI's estimate said 12 tiles for the 2× run, and 16 ran, as in the
  window. At 4× on the crop it said 9, and 9 ran. The time estimate is low by the same share at 2×.
- **Stopped tiles leave no end in the shared request log**: the four stopped tiles have a "start" record and nothing
  after it. Whether RePixel's tile job or the shared client should write it was not looked into.
- **The window opens the graphics card at start** to judge Fine detail's status on Windows: once, on the window's
  thread. How much that adds to the window's start was not measured.
- **The registry reader belongs in a shared crate** (shared rule 9): craft-ai-integrations' system probe reads card
  memory only through `nvidia-smi`. Moving it is its own PR there.

## Not done

- **Other cards:** only one card, an NVIDIA RTX 3070, has been tried. Fine detail has not run on an AMD or Intel card
  or on a card with more than 8 GB. A PC with exactly 16 GB has not been tried (this one has 64 GB).
- **Refusals:** a PC that is refused has not been seen for real. Its sentences are checked in unit tests only.
- **Linux:** not run.
- **The Mac:** not run here. The owner checks it on the Mac.
