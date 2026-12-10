// The four-lane window and logarithms against the same sums one value at a time: the same bits.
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

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

#[test]
fn window_as_one_by_one() {
    for (n, nfft) in [(1usize, 2usize), (2, 2), (5, 8), (8, 8), (9, 16), (400, 512), (403, 512)] {
        for (dc, first, preemph) in [(true, 0.03f32, 0.97f32), (false, 1.0, 0.0), (true, 1.0, 0.5)] {
            let (x, window) = (noise(n, n as u32), noise(n, 77));
            let mean = if dc { sum4(&x) / n as f32 } else { 0.0 };
            let mut want = vec![0f32; nfft];
            let mut prev = x[0] - mean;
            want[0] = prev * first * window[0];
            for j in 1..n {
                let v = x[j] - mean;
                want[j] = (v - preemph * prev) * window[j];
                prev = v;
            }
            let mut got = vec![3f32; nfft];
            windowed(&x, &window, dc, first, preemph, &mut got);
            assert_eq!(bits(&got), bits(&want), "n {n} dc {dc}");
        }
    }
}

#[test]
fn logs_as_one_by_one() {
    let odd = [0.0f32, -1.0, f32::INFINITY, f32::NAN, 1e-42, f32::MIN_POSITIVE, f32::MAX];
    for n in [1usize, 3, 4, 7, 80, 81] {
        for case in 0..odd.len() + 2 {
            let mut x: Vec<f32> = noise(n, case as u32 + n as u32).iter().map(|v| (v * 20.0).exp()).collect();
            if case < odd.len() {
                x[n / 2] = odd[case];
            }
            let (mu, sd) = (noise(n, 5), noise(n, 6).iter().map(|v| v + 2.0).collect::<Vec<f32>>());
            for (mean, std) in [(None, None), (Some(&mu[..]), None), (Some(&mu[..]), Some(&sd[..])), (None, Some(&sd[..]))] {
                let want: Vec<f32> = (0..n).map(|i| (math::ln(x[i]) - mean.map_or(0.0, |m| m[i])) / std.map_or(1.0, |s| s[i])).collect();
                let want: Vec<f32> = if mean.is_none() && std.is_none() { x.iter().map(|&v| math::ln(v)).collect() } else { want };
                // room for the split, then too little
                for room in [2 * n, 2 * n - 1] {
                    let (mut got, mut room) = (x.clone(), vec![0f32; room]);
                    logs(&mut got, &mut room, mean, std);
                    if mean.is_some() == std.is_some() {
                        assert_eq!(bits(&got), bits(&want), "n {n} case {case}");
                    } else {
                        let one: Vec<f32> = (0..n).map(|i| if let Some(m) = mean { math::ln(x[i]) - m[i] } else { math::ln(x[i]) / sd[i] }).collect();
                        assert_eq!(bits(&got), bits(&one), "n {n} case {case}");
                    }
                }
            }
        }
    }
}
