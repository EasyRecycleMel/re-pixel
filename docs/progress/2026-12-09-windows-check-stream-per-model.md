# 2026-12-09 — Windows: a stream per model, checked on the RTX 3070

[2026-12-09-card-memory-one-stream-per-model.md](2026-12-09-card-memory-one-stream-per-model.md) replaced the
process-wide stream with a stream for each loaded model, handed on when the model is dropped, and left the Windows runs
to do. They are repeated here on the same PC as
[2026-12-09-windows-card-memory-and-window.md](2026-12-09-windows-card-memory-and-window.md): Windows 10, NVIDIA RTX
3070 8 GB (driver 566.03), 63 GB of memory. The code is `aec306c`'s; `ed208f8` adds only the sample pictures. No code
changed.

## Checks

- **`cargo xtask ci`:** all six steps passed (fmt, clippy, test, xtask-test, egui-fork, layers), 248 tests.
  - Both card memory tests ran on the card and held 37.6 MB (37553536 bytes):
    - `tiles_on_new_threads_reuse_the_cards_memory`: the same after 2 tiles and after 8.
    - `a_model_loaded_again_reuses_the_cards_memory`: the same after 2 loads and after 6.
  - There is no `models/cache/` on this PC, so the real-model tests return early. The two Fine detail tests that
    caught the problem on the Mac did not run here.
- **Release build with the packaging flags:** `+crt-static`, `--locked`, `x86_64-pc-windows-msvc`, `repixel` and
  `repixel-cli`.

## The CLI, against the one-stream build

The same pictures as the earlier note:
- Web photo: a 3500×2200 crop of a 4510×3627 photo, 20 tiles.
- Photo: `docs/images/repixel-window.png`, 45 tiles.

"Process" is the CLI's own dedicated and shared video memory after each tile. The installed app stayed open and idle
during both sets of runs. Other programs on the PC held less of the card today, which is why `nvidia-smi` starts
lower.

| | One stream (earlier note) | A stream per model |
|---|---|---|
| Web photo, 20 tiles | 20 of 20 | 20 of 20 |
| — `nvidia-smi` before → after | 1711 → 1703 MiB | 1376 → 1368 MiB |
| — process, dedicated | 751 MiB after every tile | 767 MiB after every tile |
| — process, shared | 128 MiB after every tile | 128 MiB, 130 MiB from tile 5 on |
| — seconds a tile | 11.0 | 11.0 |
| Photo, 45 tiles | 45 of 45 | 45 of 45 |
| — `nvidia-smi` before → after | 1703 → 1557 MiB | 1368 → 1368 MiB |
| — process, dedicated | 1395 MiB after every tile | 1411 MiB, 1409 MiB from tile 38 on |
| — process, shared | 59 MiB after every tile | 59 MiB after every tile |
| — seconds a tile | 2.4 | 2.4 |

No out-of-memory errors. The process's highest single reading came in each run's first seconds:
- Web photo: 2100 MiB, in one reading two seconds after the start (751 MiB at most with one stream).
- Photo: 2701 MiB during the first tile (3562 MiB with one stream).

## The shared sample picture

Photo on `samples/sample-compressed.jpg` (1067 × 1600), 60 tiles. The Mac's run in the per-model note used a different
picture of the same size, which had 54 tiles.

- **CLI:** all 60 done in 150 s. `nvidia-smi`: 1262 MiB before, 1255 MiB after.
  - Tiles 2–6 took 1.5 s each, and tiles 7–60 took 2.3 s each.
  - Dedicated: 1005 MiB after tiles 1–5, then about 1305 MiB from tile 6 on, flat to the last tile (1304 MiB).
  - Shared: 56 MiB after tiles 1–6, then 72 MiB from tile 7 on.
  - The one step comes as the tiles start taking longer. Why those tiles differ was not looked into.
- **Window, release build:** the picture opened in the window, Photo started from it. All 60 tiles finished, the window
  stayed open, and nothing was written to stderr.
  - Dedicated: the same step as the CLI. 1232 MiB after tiles 1–5, then 1531–1538 MiB from tile 6 on, flat to the
    end.
  - Shared: 165 MiB after tile 1, 194 MiB from tile 8 to tile 40, then rising in steps to 217 MiB by tile 57.
    - The CLI's shared memory stayed flat, so this is the window's own, as in the earlier note (174 → 197 MiB over 45
      tiles).
    - Not looked into.
  - `nvidia-smi`: 1274 MiB before, 2823 MiB after, with the window still open and its model loaded.

The window run used the sample instead of the screenshot, at the owner's request. The screenshot's 45 tiles were run
in the window only with the one-stream build.

## Not done

- **Two models on the card at once** was not tried here. That is the case the stream per model was made for, for example
  an install checking the card while a picture is enhanced.
- The Fine detail tests in parallel: there are no cached models on this PC.
- Web photo on the sample picture.
- The window's slowly growing shared memory.
- GitHub's CI for this change was not checked.
