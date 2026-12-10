// The vector passes against the plain radix-2 passes one value at a time: the same bits.
use super::*;

fn noise(n: usize, seed: u32) -> Vec<f32> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (s >> 8) as f32 / (1 << 23) as f32 - 1.0
        })
        .collect()
}

// the tables of a real FFT of 2m points: m values for the complex passes, then a (cos, sin) pair per bin for the split
fn tables(m: usize) -> Vec<f32> {
    let turn = |k: usize, of: usize| {
        let a = -core::f64::consts::TAU * k as f64 / of as f64;
        [a.cos() as f32, a.sin() as f32]
    };
    let mut t: Vec<f32> = (0..m / 2).flat_map(|j| turn(j, m)).collect();
    t.resize(m, 0.0);
    t.extend((0..m).flat_map(|k| turn(k, 2 * m)));
    t
}

fn plain(zr: &mut [f32], zi: &mut [f32], fft: &Fft, inverse: bool) {
    let m = zr.len();
    let (mut len, mut base) = (2, 0);
    while len <= m {
        let half = len / 2;
        for start in (0..m).step_by(len) {
            for j in 0..half {
                let (w_r, w_i) = (fft.wr[base + j], if inverse { -fft.wi[base + j] } else { fft.wi[base + j] });
                let (p, q) = (start + j, start + j + half);
                let (br, bi) = (zr[q] * w_r - zi[q] * w_i, zr[q] * w_i + zi[q] * w_r);
                let (ar, ai) = (zr[p], zi[p]);
                (zr[p], zi[p], zr[q], zi[q]) = (ar + br, ai + bi, ar - br, ai - bi);
            }
        }
        base += half;
        len *= 2;
    }
}

fn scattered(frame: &[f32], fft: &Fft) -> (Vec<f32>, Vec<f32>) {
    let m = fft.bitrev.len();
    let (mut zr, mut zi) = (vec![0f32; m], vec![0f32; m]);
    for (k, &r) in fft.bitrev.iter().enumerate() {
        zr[r as usize] = frame[2 * k];
        zi[r as usize] = frame[2 * k + 1];
    }
    (zr, zi)
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

const SIZES: [usize; 11] = [1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024];

#[test]
fn forward_as_one_by_one() {
    for m in SIZES {
        let fft = Fft::new(m, &tables(m));
        let frame = noise(2 * m, m as u32);
        let (mut zr, mut zi) = scattered(&frame, &fft);
        plain(&mut zr, &mut zi, &fft, false);
        let (mut vr, mut vi) = (vec![9f32; m], vec![9f32; m]);
        forward(&frame, &mut vr, &mut vi, &fft);
        assert_eq!((bits(&vr), bits(&vi)), (bits(&zr), bits(&zi)), "m {m}");
    }
}

#[test]
fn both_directions_from_any_pass() {
    for m in SIZES {
        let fft = Fft::new(m, &tables(m));
        for inverse in [false, true] {
            let (mut zr, mut zi) = scattered(&noise(2 * m, 7 + m as u32), &fft);
            let (mut vr, mut vi) = (zr.clone(), zi.clone());
            plain(&mut zr, &mut zi, &fft, inverse);
            butterflies(&mut vr, &mut vi, &fft, inverse);
            assert_eq!((bits(&vr), bits(&vi)), (bits(&zr), bits(&zi)), "m {m} inverse {inverse}");
        }
    }
}

#[test]
fn power_as_bin_by_bin() {
    for m in SIZES {
        let (t, frame) = (tables(m), noise(2 * m, 3 * m as u32));
        let fft = Fft::new(m, &t);
        for bins in [m + 1, m, m.saturating_sub(3), 5.min(m), 3.min(m), 0] {
            let (mut z, mut want) = (vec![0f32; 2 * m], vec![0f32; bins]);
            rfft(&frame, &mut z, &fft, &t, bins, |k, re, im| want[k] = re * re + im * im);
            let (mut z2, mut got) = (vec![5f32; 2 * m], vec![5f32; bins]);
            power(&frame, &mut z2, &fft, &t, &mut got);
            assert_eq!(bits(&got), bits(&want), "m {m} bins {bins}");
            // the bins themselves against the passes one by one
            let (mut zr, mut zi) = scattered(&frame, &fft);
            plain(&mut zr, &mut zi, &fft, false);
            assert_eq!(bits(&z), bits(&[zr, zi].concat()), "m {m}");
        }
    }
}
