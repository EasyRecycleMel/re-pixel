### Problem

A built-in runner can only return its picture inline. `LoadedModel::run` returns `Vec<Output>`, and the only way a
runner in `crates/local` builds an image result today is `Payload::inline("image/png", bytes)` (the mask runners;
the LaMa runner in #211 does the same). Inline data is capped by `DEFAULT_MAX_INLINE_BYTES`, 32 MiB
(`ai-core/src/payload.rs`).

That cap is fine for masks and inpainting, which return a picture the size of the source. It does not fit
image-to-image models that enlarge: upscaling multiplies the pixel count by 4 (2×) or 16 (4×). A 12-megapixel photo
upscaled 4× is 192 megapixels, about 576 MB of 8-bit RGB before compression, and photographic content compresses
poorly with lossless PNG. Even a 2-megapixel source at 4× usually produces a PNG well over 32 MiB.

`Payload::handle(uri, media_type, size)` already exists, and `craft-ai-media` persists handle results from hosted
providers, but `RunContext` gives a runner nowhere to write a file, so no native runner can return one.

This blocks every enlarging model (the proposed `image.upscale` route, and later super-resolution video frames)
and any image-to-image result above the cap.

### Proposal

Let a native runner write a large result to a file the client owns and return it as a handle:

- `RunContext` offers a result file for the job (for example `ctx.result_file("image/png") -> (File, Payload)`),
  created in a per-job folder under the shared AI directory with owner-only permissions.
- The returned `Payload::handle(file://…)` carries the media type and the final size; the client checks it against
  an output limit (configurable, with a default far above 32 MiB) before handing it on.
- The file is removed when the job is cancelled or fails, and when the app has taken the result (or after the
  history's retention), so nothing accumulates.
- `craft-ai-media` and the apps treat it like a hosted handle result: they stream it, never load it whole.

This touches only the engine crate's runner contract (`RunContext`) and the client's result handling; the
`craft-ai-core` payload types already cover it.

### Done when

- A test runner returns a result larger than 32 MiB as a handle and the client delivers it.
- `check_runner` covers a handle result: media type, size, and the file's removal on cancel and on error.
- A cancelled job leaves no file behind (test).
- An over-limit result is refused with an error naming the limit, not written in full.

*Filed from RePixel, an independent upscaling app built on the shared Craft libraries, which needs this for its
upscale role (`image.upscale`).*
