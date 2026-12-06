# 2026-12-06 — Step 2 of the high-detail model plan: the runner crate

The owner asked to start step 2 of [design/kandinsky-imagesr.md](../design/kandinsky-imagesr.md): the runner crate,
checked against the publisher's pipeline.

## Changed

- `crates/upscale-diffusion` (new, L1): Kandinsky ImageSR 2.0 as a `craft-ai-engine` runner.
  - The contract: engine `candle-burn`, model `kandinsky-imagesr-2.0`, capability `image.upscale`. One square tile
    in (256, 512 or 1024 px for 4×, 2× or 1×) with an optional `creativity` from 0 to 8; the 1024-px tile out.
  - The transformer runs on Candle (Metal). Its blocks are quantized to 8 bits as the BF16 file is read, and
    residuals and modulation run in f32 as the publisher's do.
  - The VAE runs on Burn: the encoder in f32, the decoder in f16, convolutions in strips of 4096 output pixels.
  - The bicubic enlargement follows PyTorch's convention.
  - Weights are read tensor by tensor with every header field checked; Burn and Candle are guarded; Cancel is
    checked between blocks and stages.
  - It is not registered with the client or offered in the app yet.
- Tests (`tests/it/main.rs`):
  - the shared conformance suite, the request rules and determinism, on a synthetic model of the same architecture;
  - refused and hostile weight files;
  - bicubic against PyTorch's;
  - the real model against the publisher's pipeline, when its files are in `models/cache/`.
- Fixtures in `tests/it/reference/`, with a README and rows in `ATTRIBUTION.md`: PyTorch's bicubic of the test
  scene, and four 256-px crops of the publisher's output.
- `xtask/src/layers.rs`, `docs/architecture.md`, `docs/dependency-inventory.md`, `docs/model-integration.md`,
  `docs/model-support.md` and the design doc (a "Step 2" section).

## Checked

- **Against the publisher's own code** (kandinsky-image-sr `908daa1`, MIT; weights revision `44f95143`):
  - It ran once in a throwaway Python environment in the session's scratch folder, on the tests' own scene. One
    process passed 14 GB on the graphics card, so its per-tile path ran as three processes with its own encode,
    transformer call and decode.
  - RePixel's tiles are 47.2–53.3 dB from its result with an f32 VAE, at ×1, ×2 and ×4 and strengths 0, 4 and 8.
  - The publisher's own two precisions are 40.7–46.1 dB apart.
- **The first tile after start-up:** strips brought autotune's first VAE round trip from about 7 minutes to 51 s, at
  the default level, with warm speed and output unchanged.
- `cargo test -p repixel-upscale-diffusion`: 7 tests pass. The real-model test, run with the files linked in from the
  scratch folder, gave 46.4–50.3 dB on the crops (the floor is 42) and peaked at 8.5 GB.
- `cargo xtask ci`: all 6 steps pass (fmt, clippy, tests, xtask tests, egui-fork, layers with 14 crates). The
  real-model test skipped there, as `models/cache/` holds no copy of the model.

## Not done

- Steps 3–7 of the plan: tiles, install, engine and command line, interface, documents.
- Precise warm per-tile times from the crate itself on a quiet machine. Its first real-model run shared the
  processor with the reference run, and its tests run in the dev profile.
