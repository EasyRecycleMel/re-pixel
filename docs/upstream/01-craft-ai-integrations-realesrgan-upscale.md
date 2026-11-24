## Problem
image.upscale is a well-known capability id in craft-ai-core, but no engine has an upscaling runner and the catalogue has no Upscale image tool, so no Craft app can enlarge a picture with a local model. Requests for it are open in LightCraft (Enhance > Super Resolution, storytold/lightcraft#2438), PhotoCraft (AI upscaling in Image Size and as a neural filter, storytold/photocraft#2942, #6066, #8755) and the independent RePixel upscaler. LightCraft's open PR storytold/lightcraft#3493 already runs realesr-general-x4v3 (SRVGGNetCompact, about 4.9 MB) on LightCraft's own pure-Rust ONNX runners, measured bit-identical to onnxruntime on CPU; it lives in LightCraft's crates, which other apps cannot depend on. A shared built-in route would give every app the same model, consent, install and progress handling.

## Suggestion
Real-ESRGAN General v3 for Upscale image (built in) (model).

## Apps
lightcraft, photocraft, repixel

## Integration facts to verify
- Provider: rten
- Model/version: realesr-general-x4v3
- Capability: image.upscale
- Inputs: source
- Output media type: image/png
- Route to assess: native-engine
- Authentication: none
- Billing: free
- Data destination: local
- Publisher terms: https://github.com/xinntao/Real-ESRGAN/blob/master/LICENSE

## Publisher documentation
- https://github.com/xinntao/Real-ESRGAN
- https://github.com/xinntao/Real-ESRGAN/releases/tag/v0.2.5.0
- https://arxiv.org/abs/2107.10833

## Review boundary
This is a suggestion, not a vetted model, working connection, user binding, approval for a paid call, or permission to merge into a live build.

## Notes for review

- **Licence question before vetting.** The repository and its released `.pth` weights are under BSD-3-Clause; the
  publisher states no separate weight licence, and the training sets (DF2K, OST) were published for research.
  LightCraft's PR leaves the same question to maintainers behind a `realesrgan-model` product-policy feature.
- **Artifact.** The upstream release ships a PyTorch pickle (`realesr-general-x4v3.pth`, 4,885,111 bytes, release
  v0.2.5.0). A built-in route needs a non-executable export (ONNX or `.safetensors`) with recorded provenance.
  LightCraft's PR pins an ONNX export on Hugging Face (4,871,181 bytes, BSD-3-Clause, checked by SHA-256); reusing
  that export would avoid a second conversion.
- **Route.** rten reads ONNX files unmodified; whether it runs this graph's operators (`Conv`, `PRelu`,
  `DepthToSpace`, nearest `Resize`, `Add`, `Clip`, as LightCraft lists them) is unverified. The alternative is to
  extract LightCraft's ONNX reader and CPU/wgpu runners into a shared engine; that is LightCraft's maintainers' call.
- **Two gaps this route depends on**, proposed separately: results larger than the 32 MiB inline payload limit
  (a 4× result of an ordinary photo is far larger), and a shared overlapped-tiling helper for image-to-image
  runners.
- **Scale.** The network enlarges by 4. A 2× request is the 4× result reduced, as LightCraft's PR does; other
  sizes are an app's resampling, which apps should present as such.
