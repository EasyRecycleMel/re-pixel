//! Denoise strength for Real-ESRGAN General v3: its weights and those of its weak-denoise sibling
//! (`realesr-general-wdn-x4v3`, the same network trained to keep more noise) blended parameter by parameter, as Deep
//! Network Interpolation does (Wang et al., "Deep Network Interpolation for Continuous Imagery Effect Transition",
//! CVPR 2019): `strength × strong + (1 − strength) × weak`. Strength 1 is the General model as published.

use safetensors::SafeTensors;
use safetensors::tensor::{Dtype, TensorView};

/// The weak-denoise sibling's file, beside the General model's in the models folder.
pub const WEAK_DENOISE_WEIGHTS: &str = "realesr-general-wdn-x4v3.safetensors";
/// The General model's file there; only it has the sibling.
pub const GENERAL_WEIGHTS: &str = "realesr-general-x4v3.safetensors";

/// `strong` and `weak` (safetensors files of the same network) blended at `strength` (0 to 1), as a safetensors file;
/// `None` when the two are not the same network (a tensor missing, another shape, or not 32-bit floats).
pub fn blend_weights(strong: &[u8], weak: &[u8], strength: f32) -> Option<Vec<u8>> {
    let t = strength.clamp(0.0, 1.0);
    let (a, b) = (SafeTensors::deserialize(strong).ok()?, SafeTensors::deserialize(weak).ok()?);
    let mut blended: Vec<(String, Vec<usize>, Vec<u8>)> = Vec::new();
    for (name, x) in a.tensors() {
        let y = b.tensor(&name).ok()?;
        if x.dtype() != Dtype::F32 || y.dtype() != Dtype::F32 || x.shape() != y.shape() {
            return None;
        }
        let bytes: Vec<u8> = x
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(y.data().as_chunks::<4>().0)
            .flat_map(|(p, q)| (t * f32::from_le_bytes(*p) + (1.0 - t) * f32::from_le_bytes(*q)).to_le_bytes())
            .collect();
        blended.push((name, x.shape().to_vec(), bytes));
    }
    if blended.len() != b.len() {
        return None;
    }
    let views: Vec<(String, TensorView<'_>)> =
        blended.iter().filter_map(|(name, shape, bytes)| TensorView::new(Dtype::F32, shape.clone(), bytes).ok().map(|v| (name.clone(), v))).collect();
    if views.len() != blended.len() {
        return None;
    }
    safetensors::serialize(views, None).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(values: &[f32]) -> Vec<u8> {
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = TensorView::new(Dtype::F32, vec![values.len()], &bytes).unwrap();
        safetensors::serialize([("body.0.weight", view)], None).unwrap()
    }

    fn values(bytes: &[u8]) -> Vec<f32> {
        let st = SafeTensors::deserialize(bytes).unwrap();
        st.tensor("body.0.weight").unwrap().data().as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()
    }

    #[test]
    fn the_blend_moves_from_the_weak_weights_to_the_strong_ones() {
        let (strong, weak) = (file(&[1.0, 4.0]), file(&[3.0, 0.0]));
        assert_eq!(values(&blend_weights(&strong, &weak, 1.0).unwrap()), vec![1.0, 4.0], "full strength is the strong model");
        assert_eq!(values(&blend_weights(&strong, &weak, 0.0).unwrap()), vec![3.0, 0.0], "none is the weak one");
        let half = values(&blend_weights(&strong, &weak, 0.5).unwrap());
        assert!(half[0] > 1.0 && half[0] < 3.0 && half[1] > 0.0 && half[1] < 4.0, "between the two: {half:?}");
    }

    #[test]
    fn different_networks_do_not_blend() {
        assert!(blend_weights(&file(&[1.0, 2.0]), &file(&[1.0]), 0.5).is_none(), "another shape");
        assert!(blend_weights(&file(&[1.0]), b"not safetensors", 0.5).is_none());
    }
}
