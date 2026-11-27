//! RealPLKSR on Burn: the partial-large-kernel super-resolution network (Lee et al., "Partial Large Kernel CNNs for
//! Efficient Super-Resolution", arXiv 2404.11848) in the real-world-degradation form its published weights use.
//!
//! Learned from the paper and from published model files, not from another implementation's source: the tensor
//! names and shapes of the weights (`feats.0`, the blocks `feats.1` …, the last convolution), and the operator graph
//! of darktable's ONNX export of RealPLKSR weights (huggingface.co/darktable-org/upscale-realplksr-onnx, revision
//! 0bb636ee, MIT), which fixes what names cannot: the order inside a block, the activation (Mish, written there as
//! `x·tanh(softplus(x))`), the normalisation (a group norm of 4 groups, ε 1e-5) and the global residual (the input
//! repeated per output channel before the pixel shuffle, which is nearest-neighbour enlargement). The tests check this
//! network against that export run by an independent runtime.
//!
//! One block, on `dim` (64) features:
//! 1. channel mixer: 3×3 convolution to `2·dim`, Mish, 3×3 convolution back to `dim`;
//! 2. partial large kernel: a k×k convolution (17) on the first `pdim` (16) channels, the others passed through;
//! 3. element-wise attention: multiplied by the sigmoid of a 3×3 convolution of itself;
//! 4. refine: a 1×1 convolution;
//! 5. group norm with a learned scale and shift per channel; the block's input added back.
//!
//! The group norm averages over the whole input, so the output depends on all of it: tiles of this network never join
//! exactly, and the pipeline blends them (or runs a picture whole when it fits).

use crate::net::NetError;
use burn::prelude::*;
use burn::tensor::TensorData;
use burn::tensor::activation::{mish, sigmoid};
use burn::tensor::module::{conv2d, interpolate};
use burn::tensor::ops::{ConvOptions, InterpolateMode, InterpolateOptions};
use safetensors::{Dtype, SafeTensors};

/// The group norm's groups, from the published graph (not derivable from the weights).
const GROUPS: usize = 4;
/// The group norm's ε, from the published graph.
const EPSILON: f64 = 1e-5;

/// A convolution's weight and bias, and its padding.
pub(crate) struct Conv {
    weight: Tensor<4>,
    bias: Tensor<1>,
    padding: usize,
}

impl Conv {
    pub(crate) fn forward(&self, x: Tensor<4>) -> Tensor<4> {
        let p = self.padding;
        conv2d(x, self.weight.clone(), Some(self.bias.clone()), ConvOptions::new([1, 1], [p, p], [1, 1], 1))
    }
}

struct Block {
    mixer_in: Conv,
    mixer_out: Conv,
    large: Conv,
    attention: Conv,
    refine: Conv,
    /// The group norm's per-channel scale and shift, shaped `[1, dim, 1, 1]`.
    norm_scale: Tensor<4>,
    norm_shift: Tensor<4>,
    /// Channels the large kernel convolves.
    partial: usize,
}

/// The network, on one device.
pub(crate) struct RealPlksr {
    first: Conv,
    blocks: Vec<Block>,
    last: Conv,
    dim: usize,
    pub(crate) scale: usize,
}

/// One tensor's floats and shape, checked to be 32-bit floats.
fn read(st: &SafeTensors<'_>, name: &str) -> Result<(Vec<f32>, Vec<usize>), NetError> {
    let t = st.tensor(name).map_err(|_| NetError::Missing(name.to_owned()))?;
    if t.dtype() != Dtype::F32 {
        return Err(NetError::Dtype(name.to_owned()));
    }
    Ok((t.data().as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect(), t.shape().to_vec()))
}

fn expect(name: &str, got: &[usize], want: &[usize]) -> Result<(), NetError> {
    if got == want { Ok(()) } else { Err(NetError::Shape { name: name.to_owned(), got: got.to_vec(), want: want.to_vec() }) }
}

/// The convolution `prefix.weight` / `prefix.bias` with the weight shape `[out, input, k, k]`, padded to keep size.
pub(crate) fn conv(st: &SafeTensors<'_>, prefix: &str, out: usize, input: usize, k: usize, device: &Device) -> Result<Conv, NetError> {
    let (w_name, b_name) = (format!("{prefix}.weight"), format!("{prefix}.bias"));
    let (weight, ws) = read(st, &w_name)?;
    let (bias, bs) = read(st, &b_name)?;
    expect(&w_name, &ws, &[out, input, k, k])?;
    expect(&b_name, &bs, &[out])?;
    Ok(Conv {
        weight: Tensor::<4>::from_data(TensorData::new(weight, [out, input, k, k]), device),
        bias: Tensor::<1>::from_data(TensorData::new(bias, [out]), device),
        padding: k / 2,
    })
}

/// The first dimension of `name`'s shape, or 0.
fn leading(st: &SafeTensors<'_>, name: &str) -> usize {
    st.tensor(name).ok().and_then(|t| t.shape().first().copied()).unwrap_or(0)
}

impl RealPlksr {
    /// Whether the file's names are RealPLKSR's (the first block's channel mixer is there).
    pub(crate) fn recognises(bytes: &[u8]) -> bool {
        SafeTensors::deserialize(bytes).is_ok_and(|st| st.tensor("feats.1.channel_mixer.0.weight").is_ok())
    }

    /// Builds the network from a safetensors file's bytes, checking every name, shape and type before anything is
    /// sent to `device`.
    pub(crate) fn from_safetensors(bytes: &[u8], device: &Device) -> Result<RealPlksr, NetError> {
        let st = SafeTensors::deserialize(bytes).map_err(|_| NetError::NotSafetensors)?;
        let dim = leading(&st, "feats.0.weight");
        let first = conv(&st, "feats.0", dim, 3, 3, device)?;
        let hidden = leading(&st, "feats.1.channel_mixer.0.weight");
        let partial = leading(&st, "feats.1.lk.conv.weight");
        let kernel = st.tensor("feats.1.lk.conv.weight").ok().and_then(|t| t.shape().get(2).copied()).unwrap_or(0);
        if dim == 0 || hidden == 0 || partial == 0 || partial > dim || kernel.is_multiple_of(2) || !dim.is_multiple_of(GROUPS) {
            return Err(NetError::Missing("feats.1 (a RealPLKSR block)".to_owned()));
        }
        let mut blocks = Vec::new();
        let mut index = 1;
        while st.tensor(&format!("feats.{index}.channel_mixer.0.weight")).is_ok() {
            let p = format!("feats.{index}");
            let (scale_name, shift_name) = (format!("{p}.norm.weight"), format!("{p}.norm.bias"));
            let (scale, ss) = read(&st, &scale_name)?;
            let (shift, hs) = read(&st, &shift_name)?;
            expect(&scale_name, &ss, &[dim])?;
            expect(&shift_name, &hs, &[dim])?;
            blocks.push(Block {
                mixer_in: conv(&st, &format!("{p}.channel_mixer.0"), hidden, dim, 3, device)?,
                mixer_out: conv(&st, &format!("{p}.channel_mixer.2"), dim, hidden, 3, device)?,
                large: conv(&st, &format!("{p}.lk.conv"), partial, partial, kernel, device)?,
                attention: conv(&st, &format!("{p}.attn.f.0"), dim, dim, 3, device)?,
                refine: conv(&st, &format!("{p}.refine"), dim, dim, 1, device)?,
                norm_scale: Tensor::<1>::from_data(TensorData::new(scale, [dim]), device).reshape([1, dim, 1, 1]),
                norm_shift: Tensor::<1>::from_data(TensorData::new(shift, [dim]), device).reshape([1, dim, 1, 1]),
                partial,
            });
            index += 1;
        }
        // The last convolution follows the blocks, after any layers without weights (a dropout).
        let last_index =
            (index..index + 4).find(|i| st.tensor(&format!("feats.{i}.weight")).is_ok()).ok_or(NetError::Missing("the last convolution".to_owned()))?;
        let out = leading(&st, &format!("feats.{last_index}.weight"));
        let scale = (1..=8).find(|s| 3 * s * s == out).ok_or(NetError::Scale(out))?;
        let last = conv(&st, &format!("feats.{last_index}"), out, dim, 3, device)?;
        if blocks.is_empty() {
            return Err(NetError::Missing("feats.1 (a RealPLKSR block)".to_owned()));
        }
        Ok(RealPlksr { first, blocks, last, dim, scale })
    }

    /// `x`: `[1, 3, H, W]` RGB in 0..1. Returns `[1, 3, H·s, W·s]`, not clamped.
    fn forward(&self, x: Tensor<4>) -> Tensor<4> {
        let [_, _, h, w] = x.dims();
        let mut features = self.first.forward(x.clone());
        for block in &self.blocks {
            features = self.block(block, features, h, w);
        }
        let s = self.scale;
        let out = self.last.forward(features);
        let out = out.reshape([1, 3, s, s, h, w]).permute([0, 1, 4, 2, 5, 3]).reshape([1, 3, h * s, w * s]);
        out + interpolate(x, InterpolateOptions::new(InterpolateMode::Nearest).with_output_size([h * s, w * s]))
    }

    fn block(&self, b: &Block, input: Tensor<4>, h: usize, w: usize) -> Tensor<4> {
        let y = b.mixer_out.forward(mish(b.mixer_in.forward(input.clone())));
        let rest = self.dim - b.partial;
        let y = Tensor::cat(vec![b.large.forward(y.clone().narrow(1, 0, b.partial)), y.narrow(1, b.partial, rest)], 1);
        let y = y.clone() * sigmoid(b.attention.forward(y));
        let y = b.refine.forward(y);
        // Group norm: each group's mean and (biased) variance over its channels and every pixel.
        let grouped = y.reshape([1, GROUPS, (self.dim / GROUPS) * h * w]);
        let (variance, mean) = grouped.clone().var_mean_bias(2);
        let normed = (grouped - mean).div(variance.add_scalar(EPSILON).sqrt()).reshape([1, self.dim, h, w]);
        normed * b.norm_scale.clone() + b.norm_shift.clone() + input
    }

    /// RGB8 in (`w × h × 3` bytes), RGB8 at the network's scale out. The caller guards it: Burn may panic.
    pub(crate) fn upscale_rgb(&self, rgb: &[u8], w: usize, h: usize, device: &Device) -> Option<Vec<u8>> {
        let planar: Vec<f32> = (0..3).flat_map(|c| rgb.iter().skip(c).step_by(3).map(|v| f32::from(*v) / 255.0)).collect();
        let x = Tensor::<4>::from_data(TensorData::new(planar, [1, 3, h, w]), device);
        let y = self.forward(x).clamp(0.0, 1.0).mul_scalar(255.0).add_scalar(0.5);
        let (oh, ow) = (h * self.scale, w * self.scale);
        let y = y.reshape([3, oh * ow]).permute([1, 0]).reshape([oh * ow * 3]);
        let values = y.into_data().try_to_vec::<f32>().ok()?;
        Some(values.into_iter().map(|v| v as u8).collect())
    }
}
