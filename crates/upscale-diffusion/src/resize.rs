//! The enlargement the model's contract puts before encoding: bicubic with Keys' kernel at a = −0.75, pixel centres
//! aligned (`align_corners` false), edge pixels repeated, the result clamped to 0..1. This is the convention of
//! PyTorch's bicubic `interpolate`, which the publisher's pipeline uses; the model was trained on its output.

/// Keys' cubic kernel parameter.
const A: f32 = -0.75;

/// The four source taps and their weights for destination index `dst` of `dst_len`, from a source of `src_len`.
fn taps(dst: usize, src_len: usize, dst_len: usize) -> ([usize; 4], [f32; 4]) {
    let real = (src_len as f32 / dst_len as f32) * (dst as f32 + 0.5) - 0.5;
    let floor = real.floor();
    let t = real - floor;
    let near = |x: f32| ((A + 2.0) * x - (A + 3.0)) * x * x + 1.0;
    let far = |x: f32| ((A * x - 5.0 * A) * x + 8.0 * A) * x - 4.0 * A;
    let last = src_len as i64 - 1;
    let index = |o: i64| (floor as i64 + o).clamp(0, last) as usize;
    ([index(-1), index(0), index(1), index(2)], [far(t + 1.0), near(t), near(1.0 - t), far(2.0 - t)])
}

/// One plane of `sw × sh` values enlarged (or reduced) to `dw × dh`, clamped to 0..1.
pub fn bicubic(src: &[f32], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<f32> {
    if src.len() != sw * sh || sw == 0 || sh == 0 {
        return vec![0.0; dw * dh];
    }
    let columns: Vec<_> = (0..dw).map(|x| taps(x, sw, dw)).collect();
    let mut across = vec![0f32; dw * sh];
    for (y, row) in across.chunks_exact_mut(dw).enumerate() {
        let line = &src[y * sw..(y + 1) * sw];
        for (out, (ix, wx)) in row.iter_mut().zip(&columns) {
            *out = ix.iter().zip(wx).map(|(i, w)| line[*i] * w).sum();
        }
    }
    let mut out = vec![0f32; dw * dh];
    for (y, row) in out.chunks_exact_mut(dw).enumerate() {
        let (iy, wy) = taps(y, sh, dh);
        for (x, value) in row.iter_mut().enumerate() {
            let v: f32 = iy.iter().zip(&wy).map(|(i, w)| across[i * dw + x] * w).sum();
            *value = v.clamp(0.0, 1.0);
        }
    }
    out
}
