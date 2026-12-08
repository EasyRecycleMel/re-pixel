//! The transformer on Burn: the same network as [`crate::transformer`] (Candle), on any graphics card Burn's wgpu
//! route reaches (Metal on a Mac; Vulkan or DirectX 12 elsewhere), where Candle has only Metal and NVIDIA's CUDA.
//!
//! Each step follows the Candle version and rounds to BF16 where it does, so the two give the same velocity up to
//! rounding:
//! - the blocks' linear layers are Burn's block-scaled 8-bit tensors made from the very Q8_0 bytes Candle uses (one
//!   f16 scale and 32 signed bytes per block, from RePixel's file or quantized the same way as the publisher's file is
//!   read), multiplied in f32 and rounded to BF16;
//! - the layer norms, the queries' and keys' RMS norms, the rotary positions, the residuals and the modulation run in
//!   f32;
//! - attention runs in BF16 through Burn's attention kernel, as Candle's runs on BF16.
//!
//! The 2 × 2 patches are cut and put back on the processor, which is exact and cheap (a 128 × 128 latent).

use crate::config::{Config, LATENT_CHANNELS};
use crate::quantize::{Q8_BLOCK_BYTES, q8_0};
use crate::weights::{Dtype, Weights, WeightsError};
use crate::{Fault, LoadError};
use burn::prelude::*;
use burn::tensor::activation::{gelu, silu};
use burn::tensor::module::attention;
use burn::tensor::ops::AttentionModuleOptions;
use burn::tensor::quantization::{QuantScheme, QuantValue, ScaleDtype};
use burn::tensor::{FloatDType, TensorData, f16};

/// The epsilon of the modulated layer norms.
const LAYER_NORM_EPS: f64 = 1e-5;
/// The activations' type between steps, as in the publisher's pipeline.
const ACTIVATIONS: FloatDType = FloatDType::BF16;

/// A linear layer, `y = x Wᵀ + b`, with W kept transposed (`[in, out]`) and b as a row (`[1, out]`).
enum Linear {
    /// 8-bit weights; the bias in f32. Takes BF16, multiplies in f32, gives BF16.
    Quantized { weight: Tensor<2>, bias: Option<Tensor<2>> },
    /// Weights and bias in `dtype` (BF16 or f32).
    Plain { weight: Tensor<2>, bias: Option<Tensor<2>>, dtype: FloatDType },
}

impl Linear {
    /// `x`: `[tokens, in]`. The result `[tokens, out]` in BF16 (quantized) or the layer's own type.
    fn forward(&self, x: Tensor<2>) -> Tensor<2> {
        match self {
            Linear::Quantized { weight, bias } => {
                let y = x.cast(FloatDType::F32).matmul(weight.clone());
                match bias {
                    Some(b) => y + b.clone(),
                    None => y,
                }
                .cast(ACTIVATIONS)
            }
            Linear::Plain { weight, bias, dtype } => {
                let y = x.cast(*dtype).matmul(weight.clone());
                match bias {
                    Some(b) => y + b.clone(),
                    None => y,
                }
            }
        }
    }
}

/// One block's layers and its rows of the baked tables.
struct Block {
    query: Linear,
    key: Linear,
    value: Linear,
    out: Linear,
    /// `[head]`, f32.
    query_norm: Tensor<1>,
    key_norm: Tensor<1>,
    ff_in: Linear,
    ff_out: Linear,
    /// `[timesteps, 6 × width]`: shift, scale and gate for the attention, then for the feed-forward (f32).
    modulation: Tensor<2>,
    /// `[timesteps, width]`: the baked cross-attention output (f32).
    bias: Tensor<2>,
}

/// The network on one Burn device.
pub(crate) struct BurnTransformer {
    embed: Linear,
    blocks: Vec<Block>,
    /// `[timesteps, time width]` (f32).
    time_embed: Tensor<2>,
    out_modulation: Linear,
    out: Linear,
    /// The rotary angles' cosines and sines, `[1, tokens, head / 2, 1]` (f32).
    cos: Tensor<4>,
    sin: Tensor<4>,
    width: usize,
    heads: usize,
    head: usize,
    latent: usize,
    timesteps: usize,
    time_width: usize,
    device: Device,
}

/// How a linear layer is kept (as in the Candle version).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A block's layer: 8-bit when quantizing.
    Block,
    /// BF16, like the activations.
    Bf16,
    /// f32 (the timestep modulation, which the publisher keeps in f32).
    F32,
}

/// The 8-bit form: signed values with one f16 scale per 32 along each row.
fn scheme() -> QuantScheme {
    QuantScheme::default().with_value(QuantValue::Q8S).per_block([32], ScaleDtype::F16)
}

/// Splits Q8_0 blocks (an f16 scale, then 32 signed bytes) into values and scales; `None` unless they are exactly the
/// blocks of `values` numbers.
fn unpack(packed: &[u8], values: usize) -> Option<(Vec<i8>, Vec<f32>)> {
    if !values.is_multiple_of(32) || packed.len() != values / 32 * Q8_BLOCK_BYTES {
        return None;
    }
    let mut q = Vec::with_capacity(values);
    let mut scales = Vec::with_capacity(values / 32);
    for block in packed.as_chunks::<Q8_BLOCK_BYTES>().0 {
        let [lo, hi, rest @ ..] = block;
        scales.push(f16::from_le_bytes([*lo, *hi]).to_f32());
        q.extend(rest.iter().map(|b| i8::from_le_bytes([*b])));
    }
    (q.len() == values).then_some((q, scales))
}

struct Reader<'a> {
    weights: &'a mut Weights,
    device: &'a Device,
    quantize: bool,
}

impl Reader<'_> {
    /// The tensor `name` of `shape` in f32 (exact for BF16 and f32 files).
    fn floats<const D: usize>(&mut self, name: &str, shape: [usize; D]) -> Result<Tensor<D>, LoadError> {
        let values = self.weights.floats(name, &shape)?;
        Ok(Tensor::<D>::from_data(TensorData::new(values, shape), self.device))
    }

    /// The linear layer `prefix` from `input` to `output` features, kept as `kind` says.
    fn linear(&mut self, prefix: &str, input: usize, output: usize, bias: bool, kind: Kind) -> Result<Linear, LoadError> {
        let name = format!("{prefix}.weight");
        if self.weights.entry(&name)?.dtype == Dtype::U8 {
            if kind != Kind::Block || !input.is_multiple_of(32) {
                return Err(WeightsError::Config(format!("{name} is 8-bit where this model keeps it in full")).into());
            }
            let (_, packed) = self.weights.bytes(&name, &[output, input / 32 * Q8_BLOCK_BYTES])?;
            return self.quantized(&name, &packed, prefix, input, output, bias);
        }
        // Q8_0 packs 32 values with one scale, so the input width must divide into 32s.
        if kind == Kind::Block && self.quantize && input.is_multiple_of(32) {
            let (dtype, bytes) = self.weights.bytes(&name, &[output, input])?;
            let packed = q8_0(dtype, &bytes, &[output, input])?;
            drop(bytes);
            return self.quantized(&name, &packed, prefix, input, output, bias);
        }
        let dtype = if kind == Kind::F32 { FloatDType::F32 } else { ACTIVATIONS };
        let weight = self.floats(&name, [output, input])?.cast(dtype).transpose();
        let bias = if bias { Some(self.floats(&format!("{prefix}.bias"), [output])?.cast(dtype).unsqueeze_dim(0)) } else { None };
        Ok(Linear::Plain { weight, bias, dtype })
    }

    /// An 8-bit layer from its Q8_0 blocks, `[output, input / 32 × 34]` bytes.
    fn quantized(&mut self, name: &str, packed: &[u8], prefix: &str, input: usize, output: usize, bias: bool) -> Result<Linear, LoadError> {
        let (values, scales) = unpack(packed, output * input).ok_or_else(|| WeightsError::Config(format!("{name} is not whole 8-bit blocks")))?;
        let data = TensorData::quantized(values, [output, input], scheme(), &scales, None);
        let weight = Tensor::<2>::from_data(data, self.device).transpose();
        let bias = if bias { Some(self.floats(&format!("{prefix}.bias"), [output])?.unsqueeze_dim(0)) } else { None };
        Ok(Linear::Quantized { weight, bias })
    }
}

/// `exp(-ln(10000) · i / n)` for `i` in `0..n`: the rotary frequencies of one axis with `n` pairs.
fn frequencies(n: usize) -> Vec<f32> {
    (0..n).map(|i| (-(10_000f32).ln() * i as f32 / n as f32).exp()).collect()
}

impl BurnTransformer {
    /// Reads the network from `weights` onto `device`, checking every name and shape against `config`.
    pub(crate) fn load(weights: &mut Weights, config: &Config, device: &Device, quantize: bool) -> Result<BurnTransformer, LoadError> {
        let width = config.model_dim;
        let head = config.head_dim();
        let heads = width / head;
        let timesteps = config.baked_timesteps.len();
        let patch = LATENT_CHANNELS * 4;
        let mut r = Reader { weights, device, quantize };
        let mut blocks = Vec::with_capacity(config.num_visual_blocks);
        for i in 0..config.num_visual_blocks {
            let p = format!("visual_transformer_blocks.{i}");
            blocks.push(Block {
                query: r.linear(&format!("{p}.self_attention.to_query"), width, width, true, Kind::Block)?,
                key: r.linear(&format!("{p}.self_attention.to_key"), width, width, true, Kind::Block)?,
                value: r.linear(&format!("{p}.self_attention.to_value"), width, width, true, Kind::Block)?,
                out: r.linear(&format!("{p}.self_attention.out_layer"), width, width, true, Kind::Block)?,
                query_norm: r.floats(&format!("{p}.self_attention.query_norm.weight"), [head])?,
                key_norm: r.floats(&format!("{p}.self_attention.key_norm.weight"), [head])?,
                ff_in: r.linear(&format!("{p}.feed_forward.in_layer"), width, config.ff_dim, false, Kind::Block)?,
                ff_out: r.linear(&format!("{p}.feed_forward.out_layer"), config.ff_dim, width, false, Kind::Block)?,
                modulation: r.floats(&format!("{p}.visual_modulation_table"), [timesteps, 6 * width])?,
                bias: r.floats(&format!("{p}.xattn_bias_table"), [timesteps, width])?,
            });
            // Each block's weights reach the card before the next is read, so the processor holds one at a time.
            let _ = device.sync();
        }
        if r.weights.has(&format!("visual_transformer_blocks.{}.self_attention.to_query.weight", config.num_visual_blocks)) {
            return Err(WeightsError::Config("the weights have more blocks than the configuration".to_owned()).into());
        }
        let embed = r.linear("visual_embeddings.in_layer", patch, width, true, Kind::Bf16)?;
        let time_embed = r.floats("time_embed_table", [timesteps, config.time_dim])?;
        let out_modulation = r.linear("out_layer.modulation.out_layer", config.time_dim, 2 * width, true, Kind::F32)?;
        let out = r.linear("out_layer.out_layer", width, patch, true, Kind::Bf16)?;

        // Rotary angles: time (always position 0), then the token's row and column on the patch grid.
        let grid = config.baked_latent_size / 2;
        let [at, ah, aw] = config.axes_dims.map(|d| frequencies(d / 2));
        let mut angles = Vec::with_capacity(grid * grid * head / 2);
        for row in 0..grid {
            for col in 0..grid {
                angles.extend(at.iter().map(|_| 0.0f32));
                angles.extend(ah.iter().map(|f| row as f32 * f));
                angles.extend(aw.iter().map(|f| col as f32 * f));
            }
        }
        let shape = [1, grid * grid, head / 2, 1];
        let cos = Tensor::<4>::from_data(TensorData::new(angles.iter().map(|a| a.cos()).collect::<Vec<f32>>(), shape), device);
        let sin = Tensor::<4>::from_data(TensorData::new(angles.iter().map(|a| a.sin()).collect::<Vec<f32>>(), shape), device);
        let _ = device.sync();
        Ok(BurnTransformer {
            embed,
            blocks,
            time_embed,
            out_modulation,
            out,
            cos,
            sin,
            width,
            heads,
            head,
            latent: config.baked_latent_size,
            timesteps,
            time_width: config.time_dim,
            device: device.clone(),
        })
    }

    fn tokens(&self) -> usize {
        (self.latent / 2) * (self.latent / 2)
    }

    /// `layer_norm(x) · (scale + 1) + shift` in f32, rounded to BF16. `shift` and `scale` are rows, `[1, width]`.
    fn modulate(x: Tensor<2>, shift: Tensor<2>, scale: Tensor<2>) -> Tensor<2> {
        let x = x.cast(FloatDType::F32);
        let (var, mean) = x.clone().var_mean_bias(1);
        let normed = (x - mean) / var.add_scalar(LAYER_NORM_EPS).sqrt();
        (normed * scale.add_scalar(1.0) + shift).cast(ACTIVATIONS)
    }

    /// `x + gate · y` in f32, rounded to BF16.
    fn residual(x: Tensor<2>, y: Tensor<2>, gate: Tensor<2>) -> Tensor<2> {
        (x.cast(FloatDType::F32) + y.cast(FloatDType::F32) * gate).cast(ACTIVATIONS)
    }

    /// `[tokens, width]` to `[1, heads, tokens, head]`; queries and keys RMS-normed and rotated.
    fn heads(&self, x: Tensor<2>, norm: Option<&Tensor<1>>) -> Tensor<4> {
        let (t, h, d) = (self.tokens(), self.heads, self.head);
        let x = x.reshape([t, h, d]);
        let Some(norm) = norm else { return x.swap_dims(0, 1).reshape([1, h, t, d]) };
        let x = x.cast(FloatDType::F32);
        let rms = x.clone().square().mean_dim(2).add_scalar(f64::from(f32::EPSILON)).sqrt();
        let x = (x / rms * norm.clone().reshape([1, 1, d])).cast(ACTIVATIONS);
        // Interleaved rotary positions: each pair (2i, 2i + 1) of a head turns by the token's angle i.
        let pairs = x.swap_dims(0, 1).cast(FloatDType::F32).reshape([h, t, d / 2, 2]);
        let even = pairs.clone().slice([0..h, 0..t, 0..d / 2, 0..1]);
        let odd = pairs.slice([0..h, 0..t, 0..d / 2, 1..2]);
        let turned = Tensor::cat(vec![even.clone() * self.cos.clone() - odd.clone() * self.sin.clone(), even * self.sin.clone() + odd * self.cos.clone()], 3);
        turned.reshape([1, h, t, d]).cast(ACTIVATIONS)
    }

    fn block(&self, b: &Block, x: Tensor<2>, row: usize) -> Tensor<2> {
        let (w, t, h, d) = (self.width, self.tokens(), self.heads, self.head);
        let m = b.modulation.clone().slice([row..row + 1, 0..6 * w]);
        let part = |j: usize| m.clone().slice([0..1, j * w..(j + 1) * w]);
        let n = Self::modulate(x.clone(), part(0), part(1));
        let q = self.heads(b.query.forward(n.clone()), Some(&b.query_norm));
        let k = self.heads(b.key.forward(n.clone()), Some(&b.key_norm));
        let v = self.heads(b.value.forward(n), None);
        let options = AttentionModuleOptions { scale: Some(1.0 / (d as f64).sqrt()), ..AttentionModuleOptions::default() };
        let a = attention(q, k, v, None, None, options).reshape([h, t, d]).swap_dims(0, 1).reshape([t, w]);
        let x = Self::residual(x, b.out.forward(a), part(2));
        let x = (x.cast(FloatDType::F32) + b.bias.clone().slice([row..row + 1, 0..w])).cast(ACTIVATIONS);
        let n = Self::modulate(x.clone(), part(3), part(4));
        let f = gelu(b.ff_in.forward(n).cast(FloatDType::F32)).cast(ACTIVATIONS);
        Self::residual(x, b.ff_out.forward(f), part(5))
    }

    /// The velocity for a scaled latent `[16 × L × L]` (channel-major) at table row `row`, as `[16 × L × L]`.
    /// `stop` is asked between blocks; `progress` hears each finished block.
    pub(crate) fn velocity(&self, latent: &[f32], row: usize, stop: &dyn Fn() -> bool, progress: &dyn Fn(usize, usize)) -> Result<Vec<f32>, Fault> {
        let (l, g, c) = (self.latent, self.latent / 2, LATENT_CHANNELS);
        if latent.len() != c * l * l || row >= self.timesteps {
            return Err(Fault::Failed("the latent or the step does not fit the model".to_owned()));
        }
        // Token (r, q) holds its 2 × 2 patch as (row in patch, column in patch, channel).
        let mut patches = vec![0f32; g * g * 4 * c];
        for (i, p) in patches.iter_mut().enumerate() {
            let (token, f) = (i / (4 * c), i % (4 * c));
            let (r, q, dy, dx, ch) = (token / g, token % g, f / (2 * c), (f / c) % 2, f % c);
            *p = latent[ch * l * l + (2 * r + dy) * l + 2 * q + dx];
        }
        let x = Tensor::<2>::from_data(TensorData::new(patches, [g * g, 4 * c]), &self.device).cast(ACTIVATIONS);
        let mut x = self.embed.forward(x);
        let sync = |what: &str| self.device.sync().map_err(|e| Fault::Failed(format!("{what}: {e:?}")));
        for (i, b) in self.blocks.iter().enumerate() {
            if stop() {
                return Err(Fault::Cancelled);
            }
            x = self.block(b, x, row);
            sync("a block")?;
            progress(i + 1, self.blocks.len());
        }
        let w = self.width;
        let te = self.time_embed.clone().slice([row..row + 1, 0..self.time_width]);
        let m = self.out_modulation.forward(silu(te));
        let (shift, scale) = (m.clone().slice([0..1, 0..w]), m.slice([0..1, w..2 * w]));
        let y = self.out.forward(Self::modulate(x, shift, scale)).cast(FloatDType::F32);
        let y = y.into_data().try_into_vec::<f32>().map_err(|e| Fault::Failed(format!("reading the velocity back: {e:?}")))?;
        self.device.memory_cleanup();
        if y.len() != g * g * 4 * c {
            return Err(Fault::Failed("the velocity came back the wrong size".to_owned()));
        }
        // Each token's 64 features are (channel, row in patch, column in patch).
        let mut v = vec![0f32; c * l * l];
        for (i, value) in y.into_iter().enumerate() {
            let (token, f) = (i / (4 * c), i % (4 * c));
            let (r, q, ch, dy, dx) = (token / g, token % g, f / 4, (f / 2) % 2, f % 2);
            v[ch * l * l + (2 * r + dy) * l + 2 * q + dx] = value;
        }
        Ok(v)
    }
}
