# 2026-12-09 — Windows: every model but Fine detail, on the RTX 3070

Before the Windows port is merged, each model that had not yet run on Windows was run on the same PC as
[2026-12-09-windows-check-stream-per-model.md](2026-12-09-windows-check-stream-per-model.md): Windows 10, NVIDIA RTX
3070 8 GB (driver 566.03). The build is that note's release build with the packaging flags; later commits change only
docs and samples. The input is `samples/sample-compressed.jpg` (1067 × 1600). No code changed.

## Setup

- **A scratch AI store.** `CRAFT_AI_DIR` pointed the CLI and the window at a scratch folder, so the shared store was
  not touched. The earlier Photo and Web photo runs had used the standard store, `%LOCALAPPDATA%\ArtCraft\ai`.
- **The models.** `repixel-cli models terms` was shown for each model first, and the owner accepted the terms.
  - Downloaded and installed with `--accept-terms`: Art, Photo's faster version, Text, Compression repair and Faces.
  - General's and Web photo's files were copied from the standard models folder. `models download` checked them and
    installed them without fetching again.
  - Each install took under 9 s.

## Fine detail is refused

`repixel-cli models download fine-detail` printed the terms, the sizes and the memory it needs. It then stopped with
"cannot be installed here: Fine detail runs only on a Mac for now", and the job failed with the same sentence.
- Exit code 1, after 0.1 s.
- The scratch folder stayed empty.

## The CLI runs

"Process" is the CLI's own dedicated / shared video memory after each tile (`nvidia-smi` and the GPU process memory
counters, sampled four times a second). On the processor route the CLI holds no card memory.

| Run | Route | Jobs done | Time | A tile | `nvidia-smi` before → after | Process |
|---|---|---|---|---|---|---|
| a. `--model general` | processor (Candle) | 13 of 13 | 73.6 s | 5.8 s | 2809 → 1280 MiB (see below) | 0 / 0 MiB |
| b. `--model general --denoise 50` | processor | 13 of 13 | 74.1 s | 5.9 s | 1275 → 957 MiB | 0 / 0 MiB |
| c. `--model art` | processor | 13 of 13 | 39.0 s | 3.0 s | 952 → 947 MiB | 0 / 0 MiB |
| d. `--model photo --photo-version faster` | card (Burn) | 22 of 22 | 159.1 s | 7.2 s | 943 → 959 MiB | 768 → 1210 at tile 3, then flat / 61 → 85 |
| e. `--model text --scale 2` | card | 9 of 9 | 80.5 s | 8.4 s | 955 → 955 MiB | 452 → 900 in steps / 50 → 100 |
| f. `--model general --repair-compression 100` | repair on the card, General on the processor | 18 of 18 | 131.1 s | 8.4 s repair, 5.9 s General | 951 → 955 MiB | 602 / 52, flat |
| g. `--model general --faces` | General on the processor, the face on the card | 15 of 15 | 125.3 s | 5.9 s; the face 40.8 s | 951 → 955 MiB | 0 / 0 during General, 885 / 42 after the face |
| h. `--model web-photo` | card | 7 of 7 | 63.8 s | 8.4 s | 951 → 969 MiB | 707 after tile 1, then 602 flat / 62 → 128–130 |

- **Every run exited 0.** All 110 jobs in the scratch store's request log ended done.
- **stderr** held only progress lines ("step n of m"), in every run.
- **Run a:** the window from the earlier check was still open, holding about 1.5 GB. It was closed during tile 8, so
  `nvidia-smi` fell from 2823 to 1266 MiB.
- **The first tile on the card took longer**, except Web photo's: 9.5 s (Photo's faster version), 9.2 s (Text) and
  17.7 s (repair).
- **Faces:** 13 General tiles, then the face (40.8 s, the first time the face model ran in the process), then one more
  General tile.
- **Memory stayed flat on every card run but Text.** Text rose in steps over its 9 tiles: 452, 440, 670, then 724 three
  times, then 900 MiB. Nine tiles are too few to tell whether it levels off.
- **The card's peak** during the runs was 3.3 to 3.8 GB of 8.
- **Photo's faster version was not faster here.** It took 159 s for the picture. Photo itself took 150 s for the same
  picture with the same build (earlier note). The CLI's help says the faster version is about twice as fast.

## The pictures

Each result was shrunk back to 1067 × 1600 and compared with `samples/sample-original.jpg`. It was also compared with
the input in 16-px blocks, searched for rows and columns that step far more than their neighbours, and looked at
whole, at the face and at the hat. The input itself scores 25.78 dB against the original.

| Run | Size | Against the original | Mean R, G, B minus the original's | Looks |
|---|---|---|---|---|
| a. General | 4268 × 6400 | 26.29 dB | −0.2, +1.8, +1.8 | right |
| b. General, denoise 50 | 4268 × 6400 | 26.27 dB | −0.4, +1.7, +1.8 | right; keeps more grain (a 21 MB PNG against 15 MB) |
| c. Art | 4268 × 6400 | 25.39 dB | +4.1, +6.3, +5.5 | right; a little lighter and flatter, like a drawing |
| d. Photo, faster | 4268 × 6400 | 26.14 dB | −2.2, +0.8, +2.2 | right; the sharpest |
| e. Text, 2× | 2134 × 3200 | 22.70 dB | −8.6, −6.0, −5.9 | **colours wrong**: darker and less red, auburn hair turns dark brown |
| f. General, compression repair 100 | 4268 × 6400 | 25.88 dB | −0.2, +0.7, +1.6 | right; the JPEG blocks are gone |
| g. General with Faces | 4268 × 6400 | 26.23 dB | +0.1, +1.8, +1.7 | right; the face restored, clean, but GFPGAN's own (the freckles are gone) |
| h. Web photo | 4268 × 6400 | 25.93 dB | −4.8, −3.1, −2.2 | right; a little darker |

- **No black or garbage tiles.** No 16-px block of any result is dark where the input is not. The blocks that differ
  most from the input are on sharp edges, such as the top button: 41.7 levels at most, in General.
- **No seams.** The rows that stand out are features of the picture, not tile joins. One is the railing's lower edge at
  the far left (original y ≈ 1544: General, Repair, Text, Art); the other is the top of the hair against the sky
  (y ≈ 102: Photo's faster version). Each builds over several rows along part of the width.
- **Text changes colours, and not only on a photo.**
  - On the window screenshot (`docs/images/repixel-window.png`, the kind of picture it is made for), white text turns
    cream and the blue radio button turns dark navy. The mean moves by +2.3, +0.4, −2.8.
  - The same runner keeps the colours for Web photo and Compression repair, also RealPLKSR, both read from published
    `.safetensors`. Text is the only one of the three converted from a `.pth`.
  - Whether this is the model itself or how RePixel reads it was not found, and it was not compared with a reference.
  - It runs on Burn on the Mac too, so it is probably not Windows-specific.

## General on the graphics card

Not run, so there are no figures to compare the two routes. Neither the CLI nor the window can choose General's card
route.
- On Windows the install registers that route in the store beside the processor route, but binds the processor route
  (`prefers_gpu`).
- No engine command or panel changes the binding.
- `REPIXEL_DEVICES` chooses only the Candle runner's devices, and Candle has only the processor on Windows.

## The window

The release window, with the scratch store: General with Faces on the sample, started from the window.
- All 15 jobs finished: 13 General tiles on the processor, the face on the card in 42.4 s, then one more General tile.
- The window stayed open, and nothing was written to stderr.
- The window's own card memory: 228 MiB dedicated and 109 MiB shared during the General tiles, then 1112 and 169 MiB
  after the face model loaded.
- `nvidia-smi`: 1014 MiB before, 2123 MiB after, with the window still open and its models loaded.

## Noticed, not changed

- **`models download` without `--accept-terms`** fetches at once every model whose terms need no acceptance (all but
  Faces). The CLI's help says it shows the terms and stops unless `--accept-terms` is given.
- **The shared request log names the wrong model for three tools.** Art's jobs are logged as `realesr-general-x4v3`,
  and Text's and Compression repair's as `4xnomoswebphoto-realplksr`. Each route's weights file is the right one; the
  model id stored with the route is General's or Web photo's.
- **`docs/hardware-support.md`'s table** still says the Burn route on Windows and Linux NVIDIA "is not measured there".

## Not done

- General and Art on the graphics card, for the reason above.
- Text's colour change: the cause was not found.
- One picture only. Not run on Linux, or on AMD or Intel cards.
