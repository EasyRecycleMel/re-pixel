# 2026-12-06 — Step 6 of the high-detail model plan: interface

The owner asked to start step 6 of [design/kandinsky-imagesr.md](../design/kandinsky-imagesr.md). Asked for the two
decisions it needed, the owner chose:

- the strength control **New detail**, from **Faithful** to **Inventive** (decision 2);
- **a confirm window** before the fine-detail download (decision 4).

## Changed

- `repixel-core`: Fine detail joins the models a person picks from (`UpscaleModel::ALL`).
- `repixel-inference`: `download_room` (on `Inference`, and without one) reports what installing the fine-detail model
  needs: the free disk while it converts, the memory, what this computer has, and why it cannot be installed when it
  cannot. It reads file sizes only; the download's own check is unchanged and still refuses with the same reason.
- `repixel-engine`:
  - `models.terms` carries `needs` for `fine_detail`, with the model's typical tile time and preparing;
  - a running enhancement's job carries `seconds_left`, worked out by the worker from the tiles timed so far, or the
    expected time (measured in the session, or typical for Fine detail) until a second tile is timed;
  - the estimate and the job's expected time come from one place (`Engine::expected`).
- `repixel-cli`: `models terms fine-detail` prints the needs; a running job prints the time left; sizes of a gigabyte
  or more print in GB.
- `repixel-ui-egui`:
  - the list line "Slow · draws new detail", and a download button ending in "…" that opens the window;
  - the download window shows the needs, has no terms box when no terms need accepting, and turns Download off with
    the reason on a computer that cannot take the model;
  - the "New detail" slider (0 to 8, its ends named, its value read as "4 of 8", its note as its description) and a
    "Time" line with the estimate, while Fine detail is chosen;
  - the time left beside "tile n / N" in the panel and the status bar; a long run's progress announced every 20 s
    or more;
  - a Fine detail result says its detail was drawn by a generative model, with the level.
- Tests:
  - the time left (preparing first, then the tiles measured);
  - the window: the list line, the download window with its needs and nothing fetched on Cancel;
  - the slider moved by the arrow key, the time before the run, and the result's notice.
- Docs: the plan (a "Step 6" section; decisions 2 and 4), `feature-names.md` (New detail), `automation.md`
  (`needs`, `seconds_left`), `model-support.md`, `model-integration.md`.

## Checked

- `cargo xtask ci`: all 6 steps pass.
- The real app against the scratch AI store from step 5 (`CRAFT_AI_DIR`): Fine detail is in the list, installed, with
  its line.

## Not done

- Choosing Fine detail in the real window, and the slider, window and progress on screen. They were checked in the
  headless window only: a click sent from outside did not reach the app's window, which was behind another.
- In the headless window, Tab stops at the view bar's zoom field and never reaches the settings column, so the
  slider cannot be reached by Tab alone. Nothing in this change touches that field; it needs its own fix.
- Step 7: the documents (model-support checklist, hardware-support numbers, the parity checklist, release notes).
