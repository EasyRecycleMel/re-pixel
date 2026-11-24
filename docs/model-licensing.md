# Model licensing

Status of every model RePixel considers, as checked on 2026-11-24. **No model is approved yet.** A model
becomes "supported" only when every item of the checklist in [model-support.md](model-support.md) holds;
the code licence of a repository says nothing on its own about the weights.

RePixel ships no weights. Weights are downloaded on demand from the upstream publisher (or installed from a
local file), verified by SHA-256 and kept in the shared Craft model storage once that is adopted
([dependency-compatibility.md](dependency-compatibility.md)).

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
| Real-ESRGAN (`RealESRGAN_x4plus`, `RealESRGAN_x2plus`, `RealESRGAN_x4plus_anime_6B`, `realesr-general-x4v3`) | [xinntao/Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN) | BSD-3-Clause | Not stated separately; released as `.pth` assets on the repository's GitHub releases (v0.1.0 to v0.2.5.0). Trained on DF2K and OST, which are published for research. | BSD-3-Clause is allowed | **Candidate, pending** the weights/training-data decision. First target: `realesr-general-x4v3` (SRVGGNetCompact, 4 885 111-byte `.pth` in release v0.2.5.0). |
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

The upstream Real-ESRGAN weights are PyTorch `.pth` files, which are Python pickles. RePixel will never load
a pickle at run time (see [SECURITY.md](../SECURITY.md)). The development-only conversion path is:

1. Download the `.pth` from the upstream release and record its SHA-256.
2. Export to ONNX (or another non-executable tensor format the chosen Craft engine reads) with the upstream
   architecture code, in `scripts/model-conversion/` (not yet written).
3. Validate the exported model against the upstream PyTorch implementation on fixed inputs and record the
   largest difference.
4. Publish provenance: upstream URL, release, `.pth` SHA-256, exporter version, converted SHA-256.

LightCraft's open PR [storytold/lightcraft#3493](https://github.com/storytold/lightcraft/pull/3493) already
pins an ONNX export of `realesr-general-x4v3` on Hugging Face (BSD-3-Clause, 4 871 181 bytes, revision
`488e5dda`). If that export becomes the shared catalog entry, RePixel reuses it rather than publishing a
second conversion.
