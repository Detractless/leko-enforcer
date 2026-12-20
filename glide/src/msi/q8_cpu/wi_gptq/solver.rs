//! Deterministic batched GPTQ solver with `i2 = min(i1 + B, K)` tail clamping.

use crate::msi::gemm_q8::layout::{pack_panel, q8b_sections, KBLOCK, NR};
use crate::types::DecisionError;

#[cfg(target_os = "macos")]
#[link(name = "Accelerate", kind = "framework")]
extern "C" {
    #[link_name = "spotrf$NEWLAPACK"]
    fn spotrf(uplo: *mut i8, n: *mut i32, a: *mut f32, lda: *mut i32, info: *mut i32);
    #[link_name = "spotri$NEWLAPACK"]
    fn spotri(uplo: *mut i8, n: *mut i32, a: *mut f32, lda: *mut i32, info: *mut i32);
    #[link_name = "cblas_sgemm$NEWLAPACK"]
    fn cblas_sgemm(
        order: i32,
        trans_a: i32,
        trans_b: i32,
        m: i32,
        n: i32,
        k: i32,
        alpha: f32,
        a: *const f32,
        lda: i32,
        b: *const f32,
        ldb: i32,
        beta: f32,
        c: *mut f32,
        ldc: i32,
    );
}

/// Computes the upper-triangular Cholesky factor `U` of `inv(H + damp * mean(diag(H)) * I)`.
/// Handles zero or rank-deficient diagonals with progressive damping and never returns `NaN`/`Inf`.
pub fn hinv_chol(gram_in: &[f32], k: usize, damp: f32) -> Result<Vec<f32>, DecisionError> {
    if k == 0 || gram_in.len() != k * k {
        return Err(DecisionError::Runtime(format!("invalid Gram shape: k={k}, len={}", gram_in.len())));
    }
    let mut diag_sum = 0.0f32;
    for i in 0..k {
        let d = gram_in[i * k + i];
        diag_sum += if d.is_finite() && d > 0.0 { d } else { 0.0 };
    }
    let mean = if diag_sum > 0.0 { diag_sum / k as f32 } else { 1.0 };

    let base_damp = if damp.is_finite() && damp > 0.0 { damp } else { 0.01 };
    for mult in [1.0f32, 10.0, 100.0, 1000.0] {
        let mut h = gram_in.to_vec();
        // Symmetrize from upper triangle and replace non-positive/zero diagonals before damping.
        for r in 0..k {
            for c in (r + 1)..k {
                h[c * k + r] = h[r * k + c];
            }
            let d = h[r * k + r];
            if !d.is_finite() || d <= 0.0 {
                h[r * k + r] = 1.0;
            }
            h[r * k + r] += (base_damp * mult) * mean;
        }
        if let Some(u) = try_hinv_upper(&mut h, k) {
            if u.iter().all(|v| v.is_finite()) {
                return Ok(u);
            }
        }
    }
    Err(DecisionError::Runtime("Cholesky inversion failed even after damping escalation".into()))
}

#[cfg(target_os = "macos")]
fn try_hinv_upper(h: &mut [f32], k: usize) -> Option<Vec<f32>> {
    let mut n = k as i32;
    let mut lda = k as i32;
    let mut info = 0i32;
    let mut uplo = b'U' as i8;
    // Note: row-major upper triangle in C is column-major lower triangle in LAPACK.
    // The validated Swift solver passes uplo='U' on the symmetric matrix, mirrors h[i,j]=h[j,i],
    // runs spotrf again, and transposes into upper-triangular U. We mirror that exact sequence.
    unsafe {
        spotrf(&mut uplo, &mut n, h.as_mut_ptr(), &mut lda, &mut info);
        if info != 0 {
            return None;
        }
        spotri(&mut uplo, &mut n, h.as_mut_ptr(), &mut lda, &mut info);
        if info != 0 {
            return None;
        }
    }
    for j in 0..k {
        for i in 0..j {
            h[i * k + j] = h[j * k + i];
        }
    }
    unsafe {
        spotrf(&mut uplo, &mut n, h.as_mut_ptr(), &mut lda, &mut info);
        if info != 0 {
            return None;
        }
    }
    let mut u = vec![0.0f32; k * k];
    for j in 0..k {
        for i in 0..=j {
            u[i * k + j] = h[j * k + i];
        }
    }
    Some(u)
}

#[cfg(not(target_os = "macos"))]
fn try_hinv_upper(h: &mut [f32], k: usize) -> Option<Vec<f32>> {
    // Lower Cholesky L: H = L L^T
    let mut l = vec![0.0f32; k * k];
    for i in 0..k {
        for j in 0..=i {
            let mut sum = h[i * k + j];
            for p in 0..j {
                sum -= l[i * k + p] * l[j * k + p];
            }
            if i == j {
                if sum <= 0.0 || !sum.is_finite() {
                    return None;
                }
                l[i * k + j] = sum.sqrt();
            } else {
                l[i * k + j] = sum / l[j * k + j];
            }
        }
    }
    // Invert lower L -> L^-1
    let mut linv = vec![0.0f32; k * k];
    for i in 0..k {
        linv[i * k + i] = 1.0 / l[i * k + i];
        for j in (i + 1)..k {
            let mut sum = 0.0f32;
            for p in i..j {
                sum -= l[j * k + p] * linv[p * k + i];
            }
            linv[j * k + i] = sum / l[j * k + j];
        }
    }
    // H^-1 = L^-T L^-1
    let mut hinv = vec![0.0f32; k * k];
    for i in 0..k {
        for j in i..k {
            let mut sum = 0.0f32;
            for p in j..k {
                sum += linv[p * k + i] * linv[p * k + j];
            }
            hinv[i * k + j] = sum;
            hinv[j * k + i] = sum;
        }
    }
    // Upper Cholesky U such that U^T U = H^-1 (equivalently lower L2 of H^-1, transposed)
    let mut l2 = vec![0.0f32; k * k];
    for i in 0..k {
        for j in 0..=i {
            let mut sum = hinv[i * k + j];
            for p in 0..j {
                sum -= l2[i * k + p] * l2[j * k + p];
            }
            if i == j {
                if sum <= 0.0 || !sum.is_finite() {
                    return None;
                }
                l2[i * k + j] = sum.sqrt();
            } else {
                l2[i * k + j] = sum / l2[j * k + j];
            }
        }
    }
    let mut u = vec![0.0f32; k * k];
    for i in 0..k {
        for j in i..k {
            u[i * k + j] = l2[j * k + i];
        }
    }
    Some(u)
}

/// Runs batched GPTQ quantization over `w` (`n x k`) using upper-triangular Cholesky factor `u`.
/// Outer loop clamps `i2 = (i1 + block).min(k)` so non-multiple-`block` widths are safe.
pub fn quantize_gptq(w_in: &[f32], n: usize, k: usize, u: &[f32], block: usize) -> (Vec<i8>, Vec<f32>) {
    assert_eq!(w_in.len(), n * k);
    assert_eq!(u.len(), k * k);
    assert_eq!(k % KBLOCK, 0);
    let b = block.max(KBLOCK);
    let mut w = w_in.to_vec();
    let nb = k / KBLOCK;
    let mut codes = vec![0i8; n * k];
    let mut scales = vec![0.0f32; n * nb];
    let mut err = vec![0.0f32; n * b];

    let mut i1 = 0usize;
    while i1 < k {
        let i2 = (i1 + b).min(k);
        let blk_w = i2 - i1;
        for j in i1..i2 {
            if j % KBLOCK == 0 {
                let grp = j / KBLOCK;
                for r in 0..n {
                    let row = &w[r * k + j..r * k + j + KBLOCK];
                    let m = row.iter().fold(0.0f32, |acc, &v| acc.max(v.abs()));
                    scales[r * nb + grp] = m / 127.0;
                }
            }
            let d = u[j * k + j];
            let grp = j / KBLOCK;
            for r in 0..n {
                let s = scales[r * nb + grp];
                let x = w[r * k + j];
                let q = if s == 0.0 { 0.0 } else { (x / s).round().clamp(-127.0, 127.0) };
                codes[r * k + j] = q as i8;
                let e = (x - q * s) / d;
                err[r * b + (j - i1)] = e;
                for c in (j + 1)..i2 {
                    w[r * k + c] -= e * u[j * k + c];
                }
            }
        }
        if i2 < k {
            gemm_sub(&mut w, &err, u, n, k, i1, i2, b, blk_w);
        }
        i1 = i2;
    }
    (codes, scales)
}

#[cfg(target_os = "macos")]
#[allow(clippy::too_many_arguments)]
fn gemm_sub(w: &mut [f32], err: &[f32], u: &[f32], n: usize, k: usize, i1: usize, i2: usize, b: usize, blk_w: usize) {
    // CblasRowMajor=101, CblasNoTrans=111
    unsafe {
        cblas_sgemm(
            101,
            111,
            111,
            n as i32,
            (k - i2) as i32,
            blk_w as i32,
            -1.0,
            err.as_ptr(),
            b as i32,
            u.as_ptr().add(i1 * k + i2),
            k as i32,
            1.0,
            w.as_mut_ptr().add(i2),
            k as i32,
        );
    }
}

#[cfg(not(target_os = "macos"))]
#[allow(clippy::too_many_arguments)]
fn gemm_sub(w: &mut [f32], err: &[f32], u: &[f32], n: usize, k: usize, i1: usize, i2: usize, b: usize, blk_w: usize) {
    for r in 0..n {
        for j in 0..blk_w {
            let e = err[r * b + j];
            let u_row = &u[(i1 + j) * k + i2..(i1 + j) * k + k];
            let w_dst = &mut w[r * k + i2..r * k + k];
            for (wd, &uv) in w_dst.iter_mut().zip(u_row) {
                *wd -= e * uv;
            }
        }
    }
}

/// Packs quantized `(codes, scales)` into the exact `q8_pack.rs` panel layout with exact `colsums`.
pub fn pack_quantized(codes: &[i8], scales: &[f32], n: usize, k: usize, out: &mut [u8]) -> Result<(), DecisionError> {
    let sec = q8b_sections(n, k).ok_or_else(|| DecisionError::Runtime("invalid shape for q8 panel packing".into()))?;
    if out.len() < sec.total {
        return Err(DecisionError::Runtime("output buffer too small for q8 panel packing".into()));
    }
    let nb = k / KBLOCK;
    let (code_part, rest) = out[..sec.total].split_at_mut(sec.scales.start);
    let (scale_part, col_part) = rest.split_at_mut(sec.colsums.start - sec.scales.start);
    let dst_codes = cast_mut::<i8>(code_part, n * k);
    let dst_scales = cast_mut::<f32>(scale_part, n * nb);
    let dst_cols = cast_mut::<i32>(col_part, n * nb);

    let panels = n / NR;
    for p in 0..panels {
        let row_slice = &codes[p * NR * k..(p + 1) * NR * k];
        for b in 0..nb {
            for j in 0..NR {
                let r = p * NR + j;
                dst_scales[p * NR * nb + b * NR + j] = scales[r * nb + b];
            }
        }
        pack_panel(row_slice, k, &mut dst_codes[p * NR * k..(p + 1) * NR * k], &mut dst_cols[p * NR * nb..(p + 1) * NR * nb]);
    }
    Ok(())
}

fn cast_mut<T>(b: &mut [u8], count: usize) -> &mut [T] {
    assert!(b.as_ptr() as usize % std::mem::align_of::<T>() == 0 && count * std::mem::size_of::<T>() <= b.len());
    // SAFETY: aligned, in bounds, and i8/f32/i32 accept any bit pattern.
    unsafe { std::slice::from_raw_parts_mut(b.as_mut_ptr().cast::<T>(), count) }
}
