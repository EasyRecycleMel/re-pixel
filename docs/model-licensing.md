# Model licensing

Status of every model RePixel considers, as checked on 2026-11-24. **No model is approved for release yet.** A
model becomes "supported" only when every item of the checklist in [model-support.md](model-support.md) holds;
the code licence of a repository says nothing on its own about the weights.

RePixel ships no weights and offers none for download. A person installs a weights file they have
(`repixel-cli models install FILE`, or Image → Install Model… in the app); it is registered with the shared Craft
AI client and kept in the shared models folder.

**Development-only use (decided 2026-11-24 by the repository owner):** `realesr-general-x4v3` is used to build and
test the runner. Until the weights decision below is made, RePixel does not offer it for download, does not ship
it, and a release must not present it as a supported model.

## How each row was checked

- *Code licence*: the SPDX id GitHub reports for the repository (`gh api repos/<owner>/<repo>`), and the
  first lines of its `LICENSE` file where GitHub reports `NOASSERTION`.
- *Weights*: what the upstream release or model card states about the checkpoint itself. "Not stated" means
  the publisher states no separate weight licence; the weights then come with the repository's terms at best,
  and the training data terms still need a maintainer decision.
- Nothing in this table has been reviewed by a lawyer. It is an engineering inventory, not legal advice.

## Candidates

| Model | Repository | Code licence (verified) | Weights licence | Craft allowlist | Decision |
|---|---|---|---|---|---|
| Real-ESRGAN (`RealESRGAN_x4plus`, `RealESRGAN_x2plus`, `RealESRGAN_x4plus_anime_6B`, `realesr-general-x4v3`) | [xinntao/Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN) | BSD-3-Clause | Not stated separately; released as `.pth` assets on the repository's GitHub releases (v0.1.0 to v0.2.5.0). Trained on DF2K and OST, which are published for research. | BSD-3-Clause is allowed | `realesr-general-x4v3`: **development only**, release decision pending (SRVGGNetCompact, release v0.2.5.0, 4 885 111 bytes, SHA-256 `8dc7edb9ac80ccdc30c3a5dca6616509367f05fbc184ad95b731f05bece96292`). The other three: candidates after it. |
| SwinIR | [JingyunLiang/SwinIR](https://github.com/JingyunLiang/SwinIR) | Apache-2.0 | Not checked | Apache-2.0 is allowed | Phase 5 candidate |
| HAT | [XPixelGroup/HAT](https://github.com/XPixelGroup/HAT) | Apache-2.0 | Not checked | Allowed | Phase 5 candidate |
| SPAN | [hongyuanyu/SPAN](https://github.com/hongyuanyu/SPAN) | Apache-2.0 | Not checked | Allowed | Phase 5 candidate |
| NAFNet | [megvii-research/NAFNet](https://github.com/megvii-research/NAFNet) | MIT (GitHub says NOASSERTION; the `LICENSE` file is MIT) | Not checked | Allowed | Phase 5 candidate |
| Restormer | [swz30/Restormer](https://github.com/swz30/Restormer) | MIT | Not checked | Allowed | Phase 5 candidate |
| SCUNet | [cszn/SCUNet](https://github.com/cszn/SCUNet) | Apache-2.0 | Not checked | Allowed | Phase 5 candidate |
| FBCNN | [jiaxi-jiang/FBCNN](https://github.com/jiaxi-jiang/FBCNN) | Apache-2.0 | Not checked | Allowed | Phase 5 candidate |
| GFPGAN | [TencentARC/GFPGAN](https://github.com/TencentARC/GFPGAN) | Apache-2.0 *except third-party components listed in its LICENSE* (GitHub: NOASSERTION) | Not checked; depends on face-detection weights from other projects | Needs a per-component review | Blocked until every component is reviewed |
| SeedVR / SeedVR2 | [ByteDance-Seed/SeedVR](https://github.com/ByteDance-Seed/SeedVR) | Apache-2.0 | Not checked | Allowed | Phase 8 (experimental, generative) |
| CodeFormer | [sczhou/CodeFormer](https://github.com/sczhou/CodeFormer) | S-Lab License 1.0: **non-commercial only** | — | **Not allowed** | **Excluded** |
| SUPIR | [Fanghua-Yu/SUPIR](https://github.com/Fanghua-Yu/SUPIR) | SUPIR Software License Agreement (proprietary, SupPixel Pty Ltd) | — | **Not allowed** | **Excluded** |

## Artifact format

The upstream Real-ESRGAN weights are PyTorch `.pth` files: a zip holding a Python pickle and the raw tensors.
RePixel never runs Python and never executes a pickle. Installing a `.pth` converts it once to safetensors:

1. The file is capped at 128 MiB and read with Candle's pickle reader, a Rust interpreter of the pickle opcodes
   that builds tensors and records references to Python callables without calling them. The `params_ema`
   (else `params`) dictionary is taken.
2. Every tensor name and shape is checked against SRVGGNetCompact (`repixel-upscale-candle`, `Srvgg::from_tensors`);
   anything else is refused and no file is left behind.
3. The tensors are written as `realesr-general-x4v3.safetensors` (atomically: a `.partial` file renamed into
   place) in the shared models folder, `upscale_models/`. At run time only the safetensors file is read.

Validation of the conversion and the network (real weights, `crates/upscale-candle/tests/it`):

| Check | Largest difference (8-bit) |
|---|---|
| Candle (this runner) against rten running LightCraft's pinned ONNX export of the same weights (`09b757ac…`) | 1 |
| Metal against CPU | 1 |
| Tiled (34 px context) against a whole-picture run | 0 |

The ONNX export is an independent conversion by another party, so agreement with it checks both the converter and
the network. It is not a comparison with the upstream PyTorch code, which RePixel does not run.

LightCraft's open PR [storytold/lightcraft#3493](https://github.com/storytold/lightcraft/pull/3493) pins that ONNX
export on Hugging Face (BSD-3-Clause, 4 871 181 bytes, revision `488e5dda`). If it becomes the shared catalogue
entry, RePixel can read it through the shared rten engine instead of converting the `.pth`.
