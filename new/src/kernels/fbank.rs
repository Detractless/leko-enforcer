// Log mel filterbank features: per frame the window, the power spectrum, the mel sums and their logarithms.
use core::slice::{from_raw_parts as view, from_raw_parts_mut as view_mut};

use super::{fft, sum4, sum4_strided};
use crate::math;
use crate::ops::Fbank;
use crate::simd::{madd, F32x4};

#[cfg(test)]
mod tests;

pub(super) unsafe fn fbank(a: *mut f32, f: &Fbank, frames: usize, w: &[Vec<f32>]) {
    let s = view_mut(a.add(f.scratch), 2 * f.nfft + f.bins);
    let (frame, rest) = s.split_at_mut(f.nfft);
    let (z, power) = rest.split_at_mut(f.nfft);
    let (window, mel) = (&w[f.window], &w[f.mel]);
    let mels = f.spans.len();
    let (mean, std) = (f.mean.map(|i| &w[i][..mels]), f.std.map(|i| &w[i][..mels]));
    for fr in 0..frames {
        windowed(view(a.add(f.x + fr * f.hop), f.len), window, f.dc, f.first, f.preemph, frame);
        fft::power(frame, z, &f.plan, &w[f.fft], power);
        let o = view_mut(a.add(f.out.off + fr * f.out.rs), mels);
        for (v, &(start, count, at)) in o.iter_mut().zip(&f.spans) {
            let mut acc = 0f32;
            for (&p, &m) in power[start..start + count].iter().zip(&mel[at..at + count]) {
                acc = madd(p, m, acc);
            }
            *v = if acc < f.floor { f.floor } else { acc };
        }
        // the frame is spent: its room holds the split logarithms
        logs(o, frame, mean, std);
    }
    if f.cmn && frames > 0 {
        for mi in 0..mels {
            let col = a.add(f.out.off + mi);
            let mean = sum4_strided(col, frames, f.out.rs as isize, |v| v) / frames as f32;
            for fr in 0..frames {
                *col.add(fr * f.out.rs) -= mean;
            }
        }
    }
}

// the samples less their mean, each less a share of the one before, times the window; zeros up to the FFT size
fn windowed(x: &[f32], window: &[f32], dc: bool, first: f32, preemph: f32, frame: &mut [f32]) {
    let n = x.len();
    let (window, (head, pad)) = (&window[..n], frame.split_at_mut(n));
    let mean = if dc { sum4(x) / n as f32 } else { 0.0 };
    head[0] = (x[0] - mean) * first * window[0];
    let (mean4, pre) = (F32x4::splat(mean), F32x4::splat(preemph));
    let mut j = 1;
    while j + 4 <= n {
        // Safety: j - 1 .. j + 3 are below n, the length of the three
        unsafe {
            let (v, prev) = (F32x4::load(x.as_ptr().add(j)).sub(mean4), F32x4::load(x.as_ptr().add(j - 1)).sub(mean4));
            v.sub(pre.mul(prev)).mul(F32x4::load(window.as_ptr().add(j))).store(head.as_mut_ptr().add(j));
        }
        j += 4;
    }
    for j in j..n {
        let (v, prev) = (x[j] - mean, x[j - 1] - mean);
        head[j] = (v - preemph * prev) * window[j];
    }
    pad.fill(0.0);
}

// ln of every value in place, then less the mean and over the deviation where given. Mantissa and exponent are split one value at a
// time into `room`, the polynomial runs on four lanes; values ln treats apart (zero, negative, infinite, NaN) send the row one by one.
fn logs(o: &mut [f32], room: &mut [f32], mean: Option<&[f32]>, std: Option<&[f32]>) {
    let n = o.len();
    let mut body = 0;
    if room.len() >= 2 * n {
        let (fs, es) = room.split_at_mut(n);
        let mut plain = true;
        for ((&x, f), e) in o.iter().zip(fs.iter_mut()).zip(es.iter_mut()) {
            plain &= x > 0.0 && x < f32::INFINITY;
            (*f, *e) = math::ln_parts(x);
        }
        body = if plain { n & !3 } else { 0 };
        for i in (0..body).step_by(4) {
            // Safety: i + 3 is below n, the length of every slice here
            unsafe {
                let mut v = math::x4::ln_tail(F32x4::load(fs.as_ptr().add(i)), F32x4::load(es.as_ptr().add(i)));
                if let Some(mu) = mean {
                    v = v.sub(F32x4::load(mu[i..i + 4].as_ptr()));
                }
                if let Some(sd) = std {
                    v = v.div(F32x4::load(sd[i..i + 4].as_ptr()));
                }
                v.store(o.as_mut_ptr().add(i));
            }
        }
    }
    for i in body..n {
        let mut v = math::ln(o[i]);
        if let Some(mu) = mean {
            v -= mu[i];
        }
        if let Some(sd) = std {
            v /= sd[i];
        }
        o[i] = v;
    }
}
