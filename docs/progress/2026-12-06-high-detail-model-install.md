# 2026-12-06 — Step 4 of the high-detail model plan: install

The owner asked to start step 4 of [design/kandinsky-imagesr.md](../design/kandinsky-imagesr.md). Asked for the
decisions it needs, the owner chose:

- the name **Fine detail** (its tool "Upscale with fine detail");
- a memory floor of **16 GB**;
- to **convert the transformer to 8 bits on install, then delete the original**.

## Changed

- `repixel-upscale-diffusion`:
  - `quantize_transformer` writes RePixel's 8-bit transformer file (`QUANTIZED_FILE`). It is an ordinary safetensors
    file with each block's linear weights as Q8_0 blocks (`U8`, 34 bytes per 32 values) and every other tensor copied,
    read one tensor at a time.
  - The reader takes `U8`, and the transformer loads packed blocks after checking their exact length.
  - The working-memory estimate knows an 8-bit file.
- `repixel-inference`:
  - the tool `upscale-fine-detail` ("Upscale with fine detail", marked Planned), its three files pinned on Hugging
    Face at revision `44f95143`, and the pinned 8-bit result;
  - the runner registered with the shared client; `fine_detail_status`;
  - `Downloadable::FineDetail`: refused before any fetch below 16 GB of memory or without the disk it will write
    (plus 0.5 GB), and the original not fetched again once the 8-bit file is in place;
  - `install_fine_detail`: checks the files, converts to a temporary name, checks the result against its pin, loads
    the model once, deletes only RePixel's own downloaded original, and registers the 8-bit file.
  - `room.rs`: memory through `/usr/sbin/sysctl -n hw.memsize`, free disk through `fs4` (already in the graph); an
    unknown figure refuses nothing.
- Tests:
  - the 8-bit file gives exactly what quantizing as the file is read gives;
  - converting refuses what is not the transformer, or what is 8-bit already;
  - the room rules;
  - junk files are not installed;
  - the real install end to end, when the model's files are in `models/cache/`.
- Docs: the plan (a "Step 4" section, decisions 1, 3 and 5 recorded), `feature-names.md` (Fine detail),
  `model-support.md`, `model-licensing.md`, `dependency-inventory.md` (`fs4`), `architecture.md`, `ATTRIBUTION.md`.

## Checked

- The configuration's pin against the file Hugging Face serves at the pinned revision. Hugging Face's own size and
  SHA-256 for the VAE match the pins.
- Converting the real transformer:
  - 4 243 530 488 bytes, SHA-256 `563df6ae…0e708`, the same on two runs;
  - 6–8 s and 310 MB of memory.
- The real-model test on the 8-bit file: 47.0–50.2 dB from the publisher's pipeline, as before, in 185 s instead of
  251 s.
- The real install, from files already on disk (no network) into a scratch store: 49 s and 3.9 GB at peak. The tool
  became Ready, RePixel's own copy of the original was deleted and the person's copy kept, and installing again
  needed only the 8-bit file.
- `cargo xtask ci`: all 6 steps pass. The real-model tests skipped there, as `models/cache/` holds no copy of the model.

## Not done

- An actual download over the network: the shared downloader (resume, checks) is the one every other model uses,
  and the files' addresses and pins were checked against Hugging Face, but the 8.1 GB fetch itself was not run.
- Steps 5–7: the model in the engine and the command line (and the tool marked Shipped), the interface, the
  documents. Decisions 2 (the strength control's names) and 4 (the download confirmation) remain open.
