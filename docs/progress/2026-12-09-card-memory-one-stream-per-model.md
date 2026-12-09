# 2026-12-09 — The card's memory: a stream per model, not one for the whole process

The memory fix in [2026-12-09-windows-card-memory-and-window.md](2026-12-09-windows-card-memory-and-window.md) put
all of Burn's work on one cubecl stream for the whole process (`StreamPolicy::Single`). That stopped the growth, but
Burn work from two threads at the same time then shared the stream, and its results changed. Each loaded model now has
a stream of its own instead.

## What went wrong with one stream for the process

- **Results depended on other work.** When two threads used the card at once, about a third of a tile's values moved,
  by up to 6 of 255 (0.4 on average). The card did the same work in a different order: the picture was not broken, but
  it was no longer the same every time.
- **Caught by two Fine detail tests**, which run beside the other card tests:
  `a_tile_and_strength_always_give_the_same_result_and_the_strength_changes_it` and
  `the_8_bit_file_gives_what_quantizing_as_it_is_read_gives`.
  - They failed 2 runs of 2 on an M4 Mac, and on GitHub's macos-15 runner, whose virtual card answers.
  - They passed one at a time, and passed in parallel without the setting.
  - The Windows PC did not see it: without `models/cache/`, fewer card tests run there at once.
- **In the app** card work rarely overlaps, because jobs run one at a time. It would overlap when an install checks the
  card (the face model, the text model) while a picture is being enhanced.
- cubecl's documentation describes the setting as the behaviour of single-threaded targets (wasm, no-std).

## Changed

- **A stream per loaded model.** `LoadedBurn` and `LoadedDiffusion` each take a stream when they load and run all their
  Burn work on it (`StreamId::executes`): loading, the General model's denoise rebuild, every tile, the face check.
  - The tiles the shared engine runs on new threads reuse the model's memory pool.
  - Work of different models stays apart, as each thread's own stream kept it before.
  - cubecl's process-wide policy stays at its default, a stream per thread.
- **A dropped model hands its stream back** for the next model to load. The shared engine unloads models (when idle,
  or to make room) and loads them again later, and a stream keeps its pool after its model is gone. There are never
  more streams than models loaded at once.
- **The card check** (`graphics_card_answers`) runs on one stream of its own in each crate.
- **The same dependency**, `cubecl-environment` `=0.11.4`, now for `StreamId`; its inventory row says so.
- **upscale-burn's card tests take turns** (a lock taken in `gpu()`). The memory tests read the card memory of the
  whole process, which the other card tests added to: `tiles_on_new_threads_reuse_the_cards_memory` failed in the full
  check on the Mac (79 MB after 2 tiles, 372 MB after 8) and passed alone (29 MB both times).
- **`.gitignore`: `/samples/`**, for pictures to try the app with by hand. They stay local: stock photos and photos of
  people are not allowed as assets or fixtures (craft-contrib's clean-room standard, sections 3, 4 and 6).
- `docs/hardware-support.md`: one paragraph rewrapped to 120 columns.

## Tests

- **New: `a_model_loaded_again_reuses_the_cards_memory`.** It loads a model, runs one tile and drops it, each time on a
  new thread, and checks that the card memory Burn holds does not grow.
  - With the hand-back: 37.6 MB after 2 loads and after 6.
  - With a new stream for every load: 68.7 MB after 2 loads, 193.8 MB after 6, and it fails.
- **`tiles_on_new_threads_reuse_the_cards_memory`** holds 1.74 GB after 2 tiles and after 8, with the pools of the
  models earlier tests loaded included. With cubecl's default and no fix it fails on the Mac: 1.31 GB, then 1.50 GB.
- **The Fine detail tests** pass in parallel, 3 runs of 3.
- **`cargo xtask ci` on an M4 Mac:** all six steps passed, 248 tests, the card tests among them, running on the card.

## Checked on the Mac

The release CLI with Photo, in a scratch store, on a local 1067×1600 sample picture (54 tiles). "Footprint" is the
process's memory, which on a Mac includes what it holds on the card.
- **One picture:** all 54 tiles done in 348 s.
  - The footprint rose from 1.77 GB a fifth of the way in to 2.06 GB at nine tenths.
  - That rise is the tile blender: its sum and weight buffers for the 4268×6400 result (about 440 MB) take memory as
    tiles are written into them.
- **The same picture twice in one run:** the second picture's first 31 tiles held 2.23 GB from tile to tile.
  - The run then stopped. A cleanup of old files in the temporary folder removed the scratch copy of the model, which
    kept the original's November date, and the next tile reported the file missing. RePixel did not cause it.
- Not compared on the CLI with the build before the fix. The card tests show the Mac grew without it.

## Not done

- **Not yet run on the Windows PC.** The 20-tile Web photo, 45-tile Photo and window runs from the earlier note need
  repeating there with this change.
- **The issue text for craft-ai-integrations** (given to the owner, not filed) named the single stream as the app's
  workaround. Its workaround paragraph is replaced: a stream per loaded model, handed on when the model is dropped.
