//! GFPGAN on Burn: blind face restoration with a generative face prior (Wang et al., "Towards Real-World Blind Face
//! Restoration with Generative Facial Prior", CVPR 2021, arXiv 2101.04061), in the form of the publisher's v1.4
//! weights: a 512 × 512 aligned face in, the restored face out.
//!
//! Learned from the paper, the StyleGAN2 paper it builds on (Karras et al., arXiv 1912.04958: modulated and
//! demodulated convolutions, noise inputs, a skip generator that sums RGB outputs) and from the published model files,
//! not from another implementation's source: the tensor names and shapes of the weights, and the operator graph of an
//! ONNX export of the same weights (huggingface.co/Neus/GFPGANv1.4, revision 944e127f), which fixes what names cannot:
//! the order of the operations, the leaky ReLU slope (0.2), the √2 gain after each style convolution, the demodulation
//! ε (1e-8), resampling by 2 with bilinear half-pixel sampling, which latent each layer reads, and where the noise and
//! the spatial feature transforms go. The tests check this network against that export run by an independent runtime.
//! That export departs from the weights in one place: it has no bias of its own for the seventh style convolution and
//! adds the eighth's there (with one random noise draw baked in); this network follows the weights, and the test gives
//! it the export's choices so that what it compares is the operations.
//!
//! The network:
//! 1. a U-Net encoder: a 1×1 convolution, then residual blocks that halve the picture down to 4 × 4 (each: 3×3
//!    convolution, halve, 3×3 convolution, plus a halved 1×1 shortcut), and a last 3×3 convolution;
//! 2. the latent codes: the 4 × 4 features through one linear layer, one 512-number code per generator layer;
//! 3. the decoder side of the U-Net: residual blocks that double the picture back, each fed the encoder's features of
//!    the same size; each level makes a per-pixel scale and shift (two 3×3 convolutions each);
//! 4. a StyleGAN2 generator from a learned 4 × 4 constant: two style convolutions per level (the first doubles the
//!    picture), and after the first, half of the channels are scaled and shifted by that level's maps (the channel-split
//!    spatial feature transform); each level adds its RGB output to the previous one, enlarged.
//!
//! Colours are -1..1 in and out. The noise each style convolution adds is the fixed noise stored with the weights, so a
//! face restores the same way every time.

use crate::net::{NetError, expect, read};
use burn::prelude::*;
use burn::tensor::TensorData;
use burn::tensor::activation::leaky_relu;
use burn::tensor::module::{avg_pool2d, conv2d, interpolate};
use burn::tensor::ops::{AvgPoolOptions, ConvOptions, InterpolateMode, InterpolateOptions};
use safetensors::SafeTensors;

/// The side of the aligned face the network takes and gives.
pub const FACE_SIDE: usize = 512;
/// The negative slope of every leaky ReLU, from the published graph.
const SLOPE: f64 = 0.2;
/// The length of one latent code.
const STYLE: usize = 512;
/// Added to the sum of squares before demodulating, from the published graph.
const DEMOD_EPSILON: f64 = 1e-8;

/// A plain convolution, padded to keep size.
struct Conv {
    weight: Tensor<4>,
    bias: Option<Tensor<1>>,
    padding: usize,
}

impl Conv {
    fn forward(&self, x: Tensor<4>) -> Tensor<4> {
        let p = self.padding;
        conv2d(x, self.weight.clone(), self.bias.clone(), ConvOptions::new([1, 1], [p, p], [1, 1], 1))
    }
}

/// Doubles a picture with bilinear half-pixel sampling.
fn up2(x: Tensor<4>) -> Tensor<4> {
    let [_, _, h, w] = x.dims();
    interpolate(x, InterpolateOptions::new(InterpolateMode::Bilinear).with_align_corners(false).with_output_size([h * 2, w * 2]))
}

/// Halves a picture: bilinear half-pixel sampling at half size lands between pixels, so it is the 2 × 2 average.
fn down2(x: Tensor<4>) -> Tensor<4> {
    avg_pool2d(x, AvgPoolOptions::new([2, 2]))
}

/// A residual block of the U-Net that halves or doubles the picture.
struct ResBlock {
    conv1: Conv,
    conv2: Conv,
    skip: Conv,
    down: bool,
}

impl ResBlock {
    fn resample(&self, x: Tensor<4>) -> Tensor<4> {
        if self.down { down2(x) } else { up2(x) }
    }

    fn forward(&self, x: Tensor<4>) -> Tensor<4> {
        let y = leaky_relu(self.conv1.forward(x.clone()), SLOPE);
        let y = leaky_relu(self.conv2.forward(self.resample(y)), SLOPE);
        y + self.skip.forward(self.resample(x))
    }
}

/// A convolution whose weights are scaled per input channel by a latent code (and, for style convolutions,
/// normalised per output channel).
struct Modulated {
    /// `[out, in, k, k]`.
    weight: Tensor<4>,
    /// The latent-to-scale layer, transposed to `[STYLE, in]`, and its bias.
    modulation: Tensor<2>,
    modulation_bias: Tensor<2>,
    demodulate: bool,
    input: usize,
    padding: usize,
}

impl Modulated {
    fn forward(&self, x: Tensor<4>, latent: Tensor<2>) -> Tensor<4> {
        let scale = (latent.matmul(self.modulation.clone()) + self.modulation_bias.clone()).reshape([1, self.input, 1, 1]);
        let mut weight = self.weight.clone() * scale;
        if self.demodulate {
            let norm = weight.clone().powf_scalar(2.0).sum_dim(1).sum_dim(2).sum_dim(3);
            weight = weight * norm.add_scalar(DEMOD_EPSILON).sqrt().recip();
        }
        let p = self.padding;
        conv2d(x, weight, None, ConvOptions::new([1, 1], [p, p], [1, 1], 1))
    }
}

/// A style convolution: modulated and demodulated, √2 gain, fixed noise, bias, leaky ReLU.
struct StyleConv {
    modulated: Modulated,
    /// The stored noise times its learned strength, `[1, 1, r, r]`.
    noise: Tensor<4>,
    /// `[1, out, 1, 1]`.
    bias: Tensor<4>,
    upsample: bool,
}

impl StyleConv {
    fn forward(&self, x: Tensor<4>, latent: Tensor<2>) -> Tensor<4> {
        let x = if self.upsample { up2(x) } else { x };
        let out = self.modulated.forward(x, latent).mul_scalar(std::f64::consts::SQRT_2);
        leaky_relu(out + self.noise.clone() + self.bias.clone(), SLOPE)
    }
}

/// An RGB output: a modulated 1×1 convolution without normalisation, plus bias, plus the previous RGB enlarged.
struct ToRgb {
    modulated: Modulated,
    bias: Tensor<4>,
}

impl ToRgb {
    fn forward(&self, x: Tensor<4>, latent: Tensor<2>, previous: Option<Tensor<4>>) -> Tensor<4> {
        let out = self.modulated.forward(x, latent) + self.bias.clone();
        match previous {
            Some(skip) => out + up2(skip),
            None => out,
        }
    }
}

/// One level's per-pixel scale and shift: each two 3×3 convolutions with a leaky ReLU between.
struct Condition {
    scale: (Conv, Conv),
    shift: (Conv, Conv),
}

impl Condition {
    fn forward(&self, feat: &Tensor<4>) -> (Tensor<4>, Tensor<4>) {
        let two = |(a, b): &(Conv, Conv)| b.forward(leaky_relu(a.forward(feat.clone()), SLOPE));
        (two(&self.scale), two(&self.shift))
    }
}

/// The weights file, read by name with every shape checked before anything goes to the device.
struct Weights<'a> {
    st: SafeTensors<'a>,
    device: &'a Device,
}

impl Weights<'_> {
    fn has(&self, name: &str) -> bool {
        self.st.tensor(name).is_ok()
    }

    /// Dimension `axis` of `name`'s shape, or 0.
    fn leading(&self, name: &str, axis: usize) -> usize {
        self.st.tensor(name).ok().and_then(|t| t.shape().get(axis).copied()).unwrap_or(0)
    }

    fn floats(&self, name: &str, shape: &[usize]) -> Result<Vec<f32>, NetError> {
        let (data, got) = read(&self.st, name)?;
        expect(name, &got, shape)?;
        Ok(data)
    }

    fn tensor<const D: usize>(&self, name: &str, shape: [usize; D]) -> Result<Tensor<D>, NetError> {
        Ok(Tensor::<D>::from_data(TensorData::new(self.floats(name, &shape)?, shape), self.device))
    }

    /// `prefix.weight` `[out, input, k, k]` and, when `bias`, `prefix.bias` `[out]`.
    fn conv(&self, prefix: &str, out: usize, input: usize, k: usize, bias: bool) -> Result<Conv, NetError> {
        let weight = self.tensor(&format!("{prefix}.weight"), [out, input, k, k])?;
        let bias = if bias { Some(self.tensor(&format!("{prefix}.bias"), [out])?) } else { None };
        Ok(Conv { weight, bias, padding: k / 2 })
    }

    fn res_block(&self, prefix: &str, input: usize, down: bool) -> Result<(ResBlock, usize), NetError> {
        let out = self.leading(&format!("{prefix}.conv2.weight"), 0);
        if out == 0 {
            return Err(NetError::Missing(format!("{prefix}.conv2.weight")));
        }
        let block = ResBlock {
            conv1: self.conv(&format!("{prefix}.conv1"), input, input, 3, true)?,
            conv2: self.conv(&format!("{prefix}.conv2"), out, input, 3, true)?,
            skip: self.conv(&format!("{prefix}.skip"), out, input, 1, false)?,
            down,
        };
        Ok((block, out))
    }

    /// A modulated convolution under `prefix` (`prefix.modulated_conv.…`) from `input` channels; returns it and its
    /// output channels.
    fn modulated(&self, prefix: &str, input: usize, k: usize, demodulate: bool) -> Result<(Modulated, usize), NetError> {
        let name = format!("{prefix}.modulated_conv.weight");
        let out = self.leading(&name, 1);
        if out == 0 {
            return Err(NetError::Missing(name));
        }
        let weight = Tensor::<4>::from_data(TensorData::new(self.floats(&name, &[1, out, input, k, k])?, [out, input, k, k]), self.device);
        let modulation = self.tensor(&format!("{prefix}.modulated_conv.modulation.weight"), [input, STYLE])?.transpose();
        let modulation_bias = self.tensor(&format!("{prefix}.modulated_conv.modulation.bias"), [input])?.reshape([1, input]);
        Ok((Modulated { weight, modulation, modulation_bias, demodulate, input, padding: k / 2 }, out))
    }

    fn style_conv(&self, prefix: &str, input: usize, noise: &str, side: usize, upsample: bool) -> Result<(StyleConv, usize), NetError> {
        let (modulated, out) = self.modulated(prefix, input, 3, true)?;
        let strength = self.floats(&format!("{prefix}.weight"), &[1])?.first().copied().unwrap_or(0.0);
        let noise: Vec<f32> = self.floats(noise, &[1, 1, side, side])?.into_iter().map(|v| v * strength).collect();
        let noise = Tensor::<4>::from_data(TensorData::new(noise, [1, 1, side, side]), self.device);
        let bias = self.tensor(&format!("{prefix}.bias"), [1, out, 1, 1])?;
        Ok((StyleConv { modulated, noise, bias, upsample }, out))
    }

    fn to_rgb(&self, prefix: &str, input: usize) -> Result<ToRgb, NetError> {
        let (modulated, out) = self.modulated(prefix, input, 1, false)?;
        expect(&format!("{prefix}.modulated_conv.weight"), &[out], &[3])?;
        Ok(ToRgb { modulated, bias: self.tensor(&format!("{prefix}.bias"), [1, 3, 1, 1])? })
    }

    fn condition(&self, level: usize, channels: usize) -> Result<Condition, NetError> {
        let pair = |kind: &str| -> Result<(Conv, Conv), NetError> {
            Ok((
                self.conv(&format!("condition_{kind}.{level}.0"), channels, channels, 3, true)?,
                self.conv(&format!("condition_{kind}.{level}.2"), channels, channels, 3, true)?,
            ))
        };
        Ok(Condition { scale: pair("scale")?, shift: pair("shift")? })
    }
}

/// The network, on one device.
pub(crate) struct Gfpgan {
    first: Conv,
    down: Vec<ResBlock>,
    final_conv: Conv,
    /// The latent-code layer, transposed to `[features, codes · STYLE]`, and its bias.
    codes: Tensor<2>,
    codes_bias: Tensor<2>,
    up: Vec<ResBlock>,
    conditions: Vec<Condition>,
    constant: Tensor<4>,
    conv1: StyleConv,
    rgb1: ToRgb,
    convs: Vec<StyleConv>,
    rgbs: Vec<ToRgb>,
    /// Channels of the encoder's last features times 4 × 4.
    features: usize,
}

impl Gfpgan {
    /// Whether the file's names are GFPGAN's (the generator's constant input and the U-Net's first layer are there).
    pub(crate) fn recognises(bytes: &[u8]) -> bool {
        SafeTensors::deserialize(bytes)
            .is_ok_and(|st| st.tensor("stylegan_decoder.constant_input.weight").is_ok() && st.tensor("conv_body_first.weight").is_ok())
    }

    /// Builds the network from a safetensors file's bytes (the publisher's names, without the `params_ema.` prefix),
    /// checking every name, shape and type before anything is sent to `device`.
    pub(crate) fn from_safetensors(bytes: &[u8], device: &Device) -> Result<Gfpgan, NetError> {
        let st = SafeTensors::deserialize(bytes).map_err(|_| NetError::NotSafetensors)?;
        let w = Weights { st, device };
        let levels = (0..).take_while(|i| w.has(&format!("conv_body_down.{i}.conv1.weight"))).count();
        if levels == 0 || FACE_SIDE >> levels != 4 {
            return Err(NetError::Missing(format!("the encoder blocks that take {FACE_SIDE} pixels down to 4")));
        }
        let first_out = w.leading("conv_body_first.weight", 0);
        let first = w.conv("conv_body_first", first_out, 3, 1, true)?;
        // The encoder, keeping each level's channels for the decoder side.
        let mut down = Vec::with_capacity(levels);
        let mut skip_channels = Vec::with_capacity(levels);
        let mut channels = first_out;
        for i in 0..levels {
            let (block, out) = w.res_block(&format!("conv_body_down.{i}"), channels, true)?;
            down.push(block);
            skip_channels.push(out);
            channels = out;
        }
        let final_conv = w.conv("final_conv", channels, channels, 3, true)?;
        let features = channels * 16;
        let decoder_levels = (0..).take_while(|i| w.has(&format!("stylegan_decoder.style_convs.{i}.weight"))).count();
        if decoder_levels != 2 * levels {
            return Err(NetError::Missing(format!("{} style convolutions", 2 * levels)));
        }
        let latents = 2 * levels + 2;
        let codes = w.tensor("final_linear.weight", [latents * STYLE, features])?.transpose();
        let codes_bias = w.tensor("final_linear.bias", [latents * STYLE])?.reshape([1, latents * STYLE]);
        // The decoder side of the U-Net, and each level's scale and shift.
        let mut up = Vec::with_capacity(levels);
        let mut conditions = Vec::with_capacity(levels);
        for i in 0..levels {
            let skip = skip_channels[levels - 1 - i];
            if skip != channels {
                return Err(NetError::Shape { name: format!("conv_body_up.{i}"), got: vec![channels], want: vec![skip] });
            }
            let (block, out) = w.res_block(&format!("conv_body_up.{i}"), channels, false)?;
            up.push(block);
            conditions.push(w.condition(i, out)?);
            channels = out;
        }
        // The generator.
        let base = w.leading("stylegan_decoder.constant_input.weight", 1);
        let constant = w.tensor("stylegan_decoder.constant_input.weight", [1, base, 4, 4])?;
        let (conv1, mut channels) = w.style_conv("stylegan_decoder.style_conv1", base, "stylegan_decoder.noises.noise0", 4, false)?;
        let rgb1 = w.to_rgb("stylegan_decoder.to_rgb1", channels)?;
        let mut convs = Vec::with_capacity(2 * levels);
        let mut rgbs = Vec::with_capacity(levels);
        for level in 0..levels {
            let side = 8 << level;
            let (a, out) = w.style_conv(
                &format!("stylegan_decoder.style_convs.{}", 2 * level),
                channels,
                &format!("stylegan_decoder.noises.noise{}", 2 * level + 1),
                side,
                true,
            )?;
            // The second half of the channels takes the level's scale and shift.
            let condition = conditions.get(level).map_or(0, |c| c.scale.1.weight.dims()[0]);
            if out < condition || out - out / 2 != condition {
                return Err(NetError::Shape { name: format!("condition_scale.{level}.2.weight"), got: vec![condition], want: vec![out - out / 2] });
            }
            let (b, out) = w.style_conv(
                &format!("stylegan_decoder.style_convs.{}", 2 * level + 1),
                out,
                &format!("stylegan_decoder.noises.noise{}", 2 * level + 2),
                side,
                false,
            )?;
            convs.push(a);
            convs.push(b);
            rgbs.push(w.to_rgb(&format!("stylegan_decoder.to_rgbs.{level}"), out)?);
            channels = out;
        }
        Ok(Gfpgan { first, down, final_conv, codes, codes_bias, up, conditions, constant, conv1, rgb1, convs, rgbs, features })
    }

    /// `x`: `[1, 3, 512, 512]` RGB in -1..1. Returns the restored face, the same size, not clamped.
    fn forward(&self, x: Tensor<4>) -> Tensor<4> {
        // Encoder.
        let mut feat = leaky_relu(self.first.forward(x), SLOPE);
        let mut skips = Vec::with_capacity(self.down.len());
        for block in &self.down {
            feat = block.forward(feat);
            skips.push(feat.clone());
        }
        let feat = leaky_relu(self.final_conv.forward(feat), SLOPE);
        let codes = feat.clone().reshape([1, self.features]).matmul(self.codes.clone()) + self.codes_bias.clone();
        let latent = |i: usize| codes.clone().narrow(1, i * STYLE, STYLE);
        // Decoder side of the U-Net: each level's scale and shift.
        let mut feat = feat;
        let mut maps = Vec::with_capacity(self.up.len());
        for (i, (block, condition)) in self.up.iter().zip(&self.conditions).enumerate() {
            if let Some(skip) = skips.len().checked_sub(i + 1).and_then(|j| skips.get(j)) {
                feat = feat + skip.clone();
            }
            feat = block.forward(feat);
            maps.push(condition.forward(&feat));
        }
        // Generator.
        let mut out = self.conv1.forward(self.constant.clone(), latent(0));
        let mut rgb = self.rgb1.forward(out.clone(), latent(1), None);
        for (level, ((pair, to_rgb), (scale, shift))) in self.convs.chunks(2).zip(&self.rgbs).zip(maps).enumerate() {
            let [a, b] = pair else { continue };
            out = a.forward(out, latent(2 * level + 1));
            let channels = out.dims()[1];
            let half = channels / 2;
            let kept = out.clone().narrow(1, 0, half);
            let transformed = out.narrow(1, half, channels - half) * scale + shift;
            out = Tensor::cat(vec![kept, transformed], 1);
            out = b.forward(out, latent(2 * level + 2));
            rgb = to_rgb.forward(out.clone(), latent(2 * level + 3), Some(rgb));
        }
        rgb
    }

    /// The network's raw output for planar `-1..1` RGB, for the tests that compare it with the published export.
    pub(crate) fn forward_planar(&self, planar: Vec<f32>, device: &Device) -> Option<Vec<f32>> {
        let x = Tensor::<4>::from_data(TensorData::new(planar, [1, 3, FACE_SIDE, FACE_SIDE]), device);
        self.forward(x).into_data().try_to_vec::<f32>().ok()
    }

    /// One aligned face, RGB8 (`512 × 512 × 3` bytes), restored. The caller guards it: Burn may panic.
    pub(crate) fn restore_rgb(&self, rgb: &[u8], device: &Device) -> Option<Vec<u8>> {
        let n = FACE_SIDE * FACE_SIDE;
        if rgb.len() != n * 3 {
            return None;
        }
        let planar: Vec<f32> = (0..3).flat_map(|c| rgb.iter().skip(c).step_by(3).map(|v| f32::from(*v) / 127.5 - 1.0)).collect();
        let x = Tensor::<4>::from_data(TensorData::new(planar, [1, 3, FACE_SIDE, FACE_SIDE]), device);
        let y = self.forward(x).clamp(-1.0, 1.0).add_scalar(1.0).mul_scalar(127.5).add_scalar(0.5);
        let y = y.reshape([3, n]).permute([1, 0]).reshape([n * 3]);
        let values = y.into_data().try_to_vec::<f32>().ok()?;
        Some(values.into_iter().map(|v| v.clamp(0.0, 255.0) as u8).collect())
    }
}
