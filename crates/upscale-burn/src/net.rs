//! SRVGGNetCompact on Burn: 3×3 convolutions with a per-channel PReLU after each but the last, a pixel shuffle to
//! the model's scale, and the input enlarged by nearest neighbour added on top (Real-ESRGAN paper, arXiv 2107.10833;
//! the shapes are checked against the published weights' names, as the Candle runner checks them).

use burn::prelude::*;
use burn::tensor::TensorData;
use burn::tensor::module::{conv2d, interpolate};
use burn::tensor::ops::{ConvOptions, InterpolateMode, InterpolateOptions};
use safetensors::{Dtype, SafeTensors};
use thiserror::Error;

/// A weights file that is not this network.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum NetError {
    #[error("the file is not a safetensors file")]
    NotSafetensors,
    #[error("the weights have no {0}")]
    Missing(String),
    #[error("{name} has shape {got:?}; this network needs {want:?}")]
    Shape { name: String, got: Vec<usize>, want: Vec<usize> },
    #[error("{0} is not stored as 32-bit floats")]
    Dtype(String),
    #[error("the last layer's {0} output channels are not 3 colours times a square scale")]
    Scale(usize),
}

/// The network, on one device.
pub(crate) struct Net {
    convs: Vec<(Tensor<4>, Tensor<1>)>,
    slopes: Vec<Tensor<4>>,
    pub(crate) scale: usize,
}

/// One tensor's floats and shape, checked to be 32-bit floats.
pub(crate) fn read(st: &SafeTensors<'_>, name: &str) -> Result<(Vec<f32>, Vec<usize>), NetError> {
    let t = st.tensor(name).map_err(|_| NetError::Missing(name.to_owned()))?;
    if t.dtype() != Dtype::F32 {
        return Err(NetError::Dtype(name.to_owned()));
    }
    let data = t.data().as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
    Ok((data, t.shape().to_vec()))
}

pub(crate) fn expect(name: &str, got: &[usize], want: &[usize]) -> Result<(), NetError> {
    if got == want { Ok(()) } else { Err(NetError::Shape { name: name.to_owned(), got: got.to_vec(), want: want.to_vec() }) }
}

impl Net {
    /// Builds the network from a safetensors file's bytes, checking every name, shape and type before anything is
    /// sent to `device`. (A shape Burn was not given would panic inside it; none gets that far.)
    pub(crate) fn from_safetensors(bytes: &[u8], device: &Device) -> Result<Net, NetError> {
        let st = SafeTensors::deserialize(bytes).map_err(|_| NetError::NotSafetensors)?;
        let (first, first_shape) = read(&st, "body.0.weight")?;
        let features = first_shape.first().copied().unwrap_or(0);
        expect("body.0.weight", &first_shape, &[features, 3, 3, 3])?;
        drop(first);
        let mut layers = Vec::new();
        let mut slopes = Vec::new();
        let mut index = 0;
        loop {
            let (w_name, b_name) = (format!("body.{index}.weight"), format!("body.{index}.bias"));
            let (weight, ws) = read(&st, &w_name)?;
            let (bias, bs) = read(&st, &b_name)?;
            let out = ws.first().copied().unwrap_or(0);
            expect(&w_name, &ws, &[out, if index == 0 { 3 } else { features }, 3, 3])?;
            expect(&b_name, &bs, &[out])?;
            layers.push((weight, ws, bias, out));
            match read(&st, &format!("body.{}.weight", index + 1)) {
                Ok((slope, s)) if s == [features] && out == features => {
                    slopes.push(slope);
                    index += 2;
                }
                _ => break,
            }
        }
        let last_out = layers.last().map_or(0, |l| l.3);
        let scale = (1..=8).find(|s| 3 * s * s == last_out).ok_or(NetError::Scale(last_out))?;
        if layers.len() != slopes.len() + 1 || layers.len() < 2 {
            return Err(NetError::Missing(format!("body.{}.weight (a PReLU)", index + 1)));
        }
        let convs = layers
            .into_iter()
            .map(|(w, ws, b, out)| {
                let weight = Tensor::<4>::from_data(TensorData::new(w, [ws[0], ws[1], ws[2], ws[3]]), device);
                (weight, Tensor::<1>::from_data(TensorData::new(b, [out]), device))
            })
            .collect();
        let slopes = slopes.into_iter().map(|a| Tensor::<1>::from_data(TensorData::new(a, [features]), device).reshape([1, features, 1, 1])).collect();
        Ok(Net { convs, slopes, scale })
    }

    /// `x`: `[1, 3, H, W]` RGB in 0..1. Returns `[1, 3, H·s, W·s]`, not clamped.
    fn forward(&self, x: Tensor<4>) -> Tensor<4> {
        let [_, _, h, w] = x.dims();
        let options = ConvOptions::new([1, 1], [1, 1], [1, 1], 1);
        let mut y = x.clone();
        for (i, (weight, bias)) in self.convs.iter().enumerate() {
            y = conv2d(y, weight.clone(), Some(bias.clone()), options.clone());
            if let Some(a) = self.slopes.get(i) {
                // PReLU: max(0, y) + a · min(0, y), one slope per channel.
                let negative = y.clone().clamp_max(0.0);
                y = y.clamp_min(0.0) + negative * a.clone();
            }
        }
        let s = self.scale;
        // Pixel shuffle: channel c·s²+i·s+j becomes the pixel (y·s+i, x·s+j) of channel c.
        let y = y.reshape([1, 3, s, s, h, w]).permute([0, 1, 4, 2, 5, 3]).reshape([1, 3, h * s, w * s]);
        let base = interpolate(x, InterpolateOptions::new(InterpolateMode::Nearest).with_output_size([h * s, w * s]));
        y + base
    }

    /// RGB8 in (`w × h × 3` bytes), RGB8 at the network's scale out. The caller guards it: Burn may panic.
    pub(crate) fn upscale_rgb(&self, rgb: &[u8], w: usize, h: usize, device: &Device) -> Option<Vec<u8>> {
        let planar: Vec<f32> = (0..3).flat_map(|c| rgb.iter().skip(c).step_by(3).map(|v| f32::from(*v) / 255.0)).collect();
        let x = Tensor::<4>::from_data(TensorData::new(planar, [1, 3, h, w]), device);
        let y = self.forward(x).clamp(0.0, 1.0).mul_scalar(255.0).add_scalar(0.5);
        let (oh, ow) = (h * self.scale, w * self.scale);
        let y = y.reshape([3, oh * ow]).permute([1, 0]).reshape([oh * ow * 3]);
        let values = y.into_data().try_to_vec::<f32>().ok()?;
        // 0.5 was added above, so truncation rounds; the clamp keeps every value in 0..=255.5.
        Some(values.into_iter().map(|v| v as u8).collect())
    }
}
