//! Parity on real speech: a 16 kHz mono 16-bit wav through Timbre and Focus the way alkove-core feeds them.
//!   speech_parity print timbre.alk voice.wav print.f32 [--hop 12000]
//!   speech_parity stream focus.alk in.wav print.f32 out_prefix [--sample voice.wav] [--at secs] [--secs N] [--peak P] [--mix other.wav gain]
//!   speech_parity compare ref.f32 new.f32 [--frame 256] [--block 160000] [--tol 1e-5]
//! `print` is core's `Timbre::windows`: 1.5 s windows, half overlapping (`--hop 8000` is the far pass's stride on a
//! stream), `set_len` then one run each. It writes the print Focus takes (the mean of the embeddings, made unit; core
//! also drops the 10 % least alike past 10 windows, not done here) and, in `print.f32.windows`, every window's
//! embedding then id, to compare.
//! `stream` is core's `Focus`: the main plan, the print set once, one run per hop of 256 samples, the state carried
//! for the whole file. Where the model has `split` and `sample` plans, the sample (the first 4.5 s of `--sample`, the
//! input by default, as the 3 windows the stream pools) is levelled as `sample_of` does, read through the `sample`
//! plan a frame at a time, its keys and values given to `split`, which takes over at `--at` seconds (0: before the
//! first hop) from nothing but the last hop heard, its user output faded in over the front's for 16 hops when the
//! stream was live. Every output of every plan goes to `out_prefix.<plan>.<output>.f32` (raw little-endian f32),
//! the split's from the hop it takes over, the sample's keys and values to `out_prefix.sample.bank.f32`.
//! The input: the wav repeated up to `--secs`, `--mix` adds another wav (repeated) times a gain, `--peak` scales
//! to that peak, then the 16-bit grid again, as the app's worker gets it. Core's input gain and narrow-band noise
//! (chain.rs) are left out: neither touches speech at a normal level.
//! `compare` prints the reference's RMS and peak, the largest absolute difference and its frame, the RMS of the
//! difference and the largest difference per block (10 s of audio by default); it exits 1 at or over `--tol`.

use std::sync::Arc;

use alkove_engine::{Model, Session};

const RATE: usize = 16000;
const HOP: usize = 256;
const WINDOW: usize = 24000;
// core's focus.rs: 3 s of speech at one level, a quarter second of fade
const SAMPLE: usize = 48000;
const SAMPLE_FRAMES: usize = SAMPLE / HOP + 1;
const SAMPLE_LEVEL: f64 = 0.05;
const SPEECH_FRAME: usize = 320;
const FADE: usize = 16;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let code = match args.get(1).map(String::as_str) {
        Some("print") if args.len() >= 5 => print(&args),
        Some("stream") if args.len() >= 6 => stream(&args),
        Some("compare") if args.len() >= 4 => compare(&args),
        _ => {
            eprintln!("usage: speech_parity print timbre.alk voice.wav print.f32 [--hop N] | stream focus.alk in.wav print.f32 out_prefix [--sample voice.wav] [--at secs] [--secs N] [--peak P] [--mix other.wav gain] | compare ref.f32 new.f32 [--frame N] [--block N] [--tol T]");
            2
        }
    };
    std::process::exit(code);
}

// the value after a flag, and the one after that (`--mix file gain`)
fn flag(args: &[String], name: &str, nth: usize) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1 + nth)).cloned()
}

fn number<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    flag(args, name, 0).map_or(default, |v| v.parse().unwrap_or_else(|_| panic!("{name}: a number")))
}

// `Model::load` on the file's bytes: the reference engine has no `Model::open`
fn load(path: &str) -> Arc<Model> {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    Arc::new(Model::load(&bytes).unwrap_or_else(|e| panic!("load {path}: {e}")))
}

// the first channel of a 16 kHz 16-bit PCM wav, as floats in [-1, 1)
fn wav(path: &str) -> Vec<f32> {
    let b = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    assert!(b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WAVE", "{path}: not a wav file");
    let int = |at: usize, n: usize| b[at..at + n].iter().rev().fold(0usize, |v, &x| v << 8 | x as usize);
    let (mut at, mut channels) = (12, 0);
    while at + 8 <= b.len() {
        let (id, len, body) = (&b[at..at + 4], int(at + 4, 4), at + 8);
        if id == b"fmt " {
            assert!(int(body, 2) == 1 && int(body + 14, 2) == 16 && int(body + 4, 4) == RATE, "{path}: not 16 kHz 16-bit PCM");
            channels = int(body + 2, 2);
        } else if id == b"data" {
            assert!(channels > 0, "{path}: data before fmt");
            let end = (body + len).min(b.len());
            return b[body..end].chunks_exact(2 * channels).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
        }
        at = body + len + (len & 1);
    }
    panic!("{path}: no data chunk");
}

fn floats(path: &str) -> Vec<f32> {
    let b = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

fn put(path: &str, values: &[f32]) {
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("write {path}: {e}"));
    println!("wrote {} floats to {path}", values.len());
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&v| v as f64 * v as f64).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

fn print(args: &[String]) -> i32 {
    let mut net = Session::new(load(&args[2])).expect("a session");
    let pcm = wav(&args[3]);
    let hop: usize = number(args, "--hop", WINDOW / 2);
    let min = net.plan().frames().expect("timbre: an input of any length").min_len;
    assert!(pcm.len() >= min, "{}: {} samples, Timbre needs at least {min}", args[3], pcm.len());
    let spans: Vec<(usize, usize)> = if pcm.len() <= WINDOW { vec![(0, pcm.len())] } else { (0..=pcm.len() - WINDOW).step_by(hop).map(|i| (i, WINDOW)).collect() };
    let (mut mean, mut all) = (Vec::new(), Vec::new());
    for &(i, n) in &spans {
        net.set_len(n).expect("a length Timbre takes");
        net.input_mut("audio").expect("timbre: an audio input")[..n].copy_from_slice(&pcm[i..i + n]);
        net.run();
        let e = net.output("embedding").expect("timbre: an embedding");
        if mean.is_empty() {
            mean = vec![0.0f32; e.len()];
        }
        // summed in float32, as core's `mean`
        mean.iter_mut().zip(e).for_each(|(m, &v)| *m = (*m as f64 + v as f64) as f32);
        all.extend_from_slice(e);
        all.extend_from_slice(net.output("id").expect("timbre: an id"));
    }
    let norm = mean.iter().map(|&v| v as f64 * v as f64).sum::<f64>().sqrt();
    let unit: Vec<f32> = mean.iter().map(|&v| (v as f64 / if norm > 0.0 { norm } else { 1.0 }) as f32).collect();
    println!("{} windows of {} s, every {hop} samples, {} floats each", spans.len(), spans[0].1 as f64 / RATE as f64, all.len() / spans.len());
    put(&args[4], &unit);
    put(&format!("{}.windows", args[4]), &all);
    0
}

// what the stream is fed: repeated, mixed, scaled, on the 16-bit grid
fn input(args: &[String]) -> Vec<f32> {
    let x = wav(&args[3]);
    let n = flag(args, "--secs", 0).map_or(x.len(), |s| s.parse::<usize>().expect("--secs N") * RATE);
    let mut y: Vec<f32> = (0..n).map(|i| x[i % x.len()]).collect();
    if let Some(other) = flag(args, "--mix", 0) {
        let (o, gain) = (wav(&other), flag(args, "--mix", 1).and_then(|g| g.parse::<f32>().ok()).expect("--mix other.wav gain"));
        y.iter_mut().enumerate().for_each(|(i, v)| *v += gain * o[i % o.len()]);
    }
    if let Some(peak) = flag(args, "--peak", 0) {
        let top = y.iter().fold(0f32, |m, v| m.max(v.abs()));
        let gain = peak.parse::<f32>().expect("--peak P") / top;
        y.iter_mut().for_each(|v| *v *= gain);
    }
    y.iter_mut().for_each(|v| *v = (*v * 32768.0).round().clamp(-32768.0, 32767.0) / 32768.0);
    println!("input: {} samples ({:.1} s), rms {:.4}, peak {:.4}", y.len(), y.len() as f64 / RATE as f64, rms(&y), y.iter().fold(0f32, |m, v| m.max(v.abs())));
    y
}

// core's `sample_of`: the speech of a recording (20 ms frames within 35 dB of the loudest), its first 3 s at one
// level, repeated up to 3 s, mirrored by a hop at both ends
fn sample_of(pcm: &[f32]) -> Option<Vec<f32>> {
    let power = |f: &[f32]| f.iter().map(|&v| v as f64 * v as f64).sum::<f64>() / f.len() as f64;
    let frames: Vec<&[f32]> = pcm.chunks_exact(SPEECH_FRAME).collect();
    let top = frames.iter().map(|f| power(f)).fold(0.0, f64::max);
    let floor = top * 10f64.powf(-3.5);
    let speech: Vec<f32> = frames.iter().filter(|f| power(f) > floor).take(SAMPLE / SPEECH_FRAME).flat_map(|f| f.iter().copied()).collect();
    if top <= 0.0 || speech.len() < 50 * SPEECH_FRAME {
        return None;
    }
    let gain = SAMPLE_LEVEL / (power(&speech).sqrt() + 1e-9);
    let level: Vec<f32> = (0..SAMPLE).map(|i| (speech[i % speech.len()] as f64 * gain) as f32).collect();
    let mut out: Vec<f32> = (1..=HOP).rev().map(|i| level[i]).collect();
    out.extend_from_slice(&level);
    out.extend((0..HOP).map(|i| level[SAMPLE - 2 - i]));
    out.truncate((SAMPLE_FRAMES + 1) * HOP);
    Some(out)
}

// core's `Told::begin` and `read`, at once: the sample through its plan, one frame in `every` kept as what `split`
// attends to; the keys then the values come back
fn read_sample(sample: &mut Session, split: &mut Session, wave: &[f32]) -> Vec<f32> {
    let shape = split.plan().inputs().iter().find(|io| io.name == "keys").expect("split: a keys input").shape.clone();
    let (rows, dims, frames) = (shape[0] * shape[1], shape[2], shape[3]);
    let every = SAMPLE_FRAMES.div_ceil(frames);
    let mut state = vec![0.0f32; sample.plan().state_len()];
    state[..HOP].copy_from_slice(&wave[..HOP]);
    sample.set_state(&state);
    let mut bank = vec![0.0f32; 2 * rows * dims * frames];
    let (keys, values) = bank.split_at_mut(rows * dims * frames);
    for j in 1..=SAMPLE_FRAMES {
        sample.input_mut("audio").expect("sample: an audio input").copy_from_slice(&wave[j * HOP..][..HOP]);
        sample.run();
        if (j - 1) % every != 0 || (j - 1) / every >= frames {
            continue;
        }
        let m = (j - 1) / every;
        for (r, row) in sample.output("key").expect("sample: a key").chunks_exact(dims).enumerate() {
            for (d, &v) in row.iter().enumerate() {
                keys[(r * dims + d) * frames + m] = v;
            }
        }
        for (r, row) in sample.output("value").expect("sample: a value").chunks_exact(dims).enumerate() {
            values[(r * frames + m) * dims..][..dims].copy_from_slice(row);
        }
    }
    split.input_mut("keys").expect("checked").copy_from_slice(keys);
    split.input_mut("values").expect("split: a values input").copy_from_slice(values);
    bank
}

// one run on a hop, every output of the plan appended to its own vector
fn hop_through(s: &mut Session, hop: &[f32], outs: &mut [(String, Vec<f32>)]) {
    s.input_mut("audio").expect("an audio input").copy_from_slice(hop);
    s.run();
    for (name, values) in outs.iter_mut() {
        values.extend_from_slice(s.output(name).expect("an output of the plan"));
    }
}

fn outputs(s: &Session) -> Vec<(String, Vec<f32>)> {
    s.plan().outputs().iter().map(|io| (io.name.clone(), Vec::new())).collect()
}

fn stream(args: &[String]) -> i32 {
    let model = load(&args[2]);
    let (x, print, prefix) = (input(args), floats(&args[4]), &args[5]);
    let by_name = |name: &str| model.plans().iter().position(|p| p.name == name).map(|i| Session::of(model.clone(), i).expect("a session"));
    let mut net = Session::new(model.clone()).expect("a session");
    net.input_mut("print").expect("focus: a print input")[..print.len()].copy_from_slice(&print);
    let mut front = outputs(&net);
    let mut told = match (by_name("split"), by_name("sample")) {
        (Some(mut split), Some(sample)) => {
            split.input_mut("print").expect("split: a print input")[..print.len()].copy_from_slice(&print);
            let voice = flag(args, "--sample", 0).map_or_else(|| x.clone(), |p| wav(&p));
            let wave = sample_of(&voice[..voice.len().min(3 * WINDOW)]).expect("a second of speech in the sample");
            let outs = outputs(&split);
            Some((split, sample, wave, outs))
        }
        _ => None,
    };
    let at = (number(args, "--at", 0.0f64) * RATE as f64) as usize / HOP;
    let (mut on, mut since) = (false, FADE);
    for (k, hop) in x.chunks_exact(HOP).enumerate() {
        let Some((split, sample, wave, outs)) = &mut told else {
            hop_through(&mut net, hop, &mut front);
            continue;
        };
        if k == at {
            put(&format!("{prefix}.sample.bank.f32"), &read_sample(sample, split, wave));
            // core's `Focus::step` when the sample comes in: of the front's state, the last hop heard alone
            let (n, mut state) = (net.plan().state_len(), vec![0.0f32; split.plan().state_len()]);
            net.state(&mut state[..n]);
            since = if state[..n].iter().any(|&v| v != 0.0) { 0 } else { FADE };
            state[HOP..].fill(0.0);
            split.set_state(&state);
            on = true;
        }
        hop_through(&mut net, hop, &mut front);
        if !on {
            continue;
        }
        hop_through(split, hop, outs);
        if since < FADE {
            let ahead = &front.iter().find(|o| o.0 == "audio_out").expect("focus: an audio_out").1;
            let user = &mut outs.iter_mut().find(|o| o.0 == "user_out").expect("split: a user_out").1;
            let (from, start) = (ahead.len() - HOP, user.len() - HOP);
            for i in 0..HOP {
                let g = (since * HOP + i) as f32 / (FADE * HOP) as f32;
                user[start + i] = g * user[start + i] + (1.0 - g) * ahead[from + i];
            }
            since += 1;
        }
    }
    for (name, values) in &front {
        put(&format!("{prefix}.{}.{name}.f32", net.plan().name), values);
    }
    if let Some((split, _, _, outs)) = &told {
        for (name, values) in outs {
            put(&format!("{prefix}.{}.{name}.f32", split.plan().name), values);
        }
    }
    0
}

fn compare(args: &[String]) -> i32 {
    let (a, b) = (floats(&args[2]), floats(&args[3]));
    let (frame, block, tol) = (number(args, "--frame", HOP), number(args, "--block", 10 * RATE), number(args, "--tol", 1e-5f64));
    if a.len() != b.len() {
        println!("FAIL: {} floats in {}, {} in {}", a.len(), args[2], b.len(), args[3]);
        return 1;
    }
    let (mut max, mut at, mut sq, mut differing, mut bad) = (0f64, 0usize, 0f64, 0usize, false);
    let mut blocks = vec![0f64; a.len().div_ceil(block)];
    for (i, (&u, &v)) in a.iter().zip(&b).enumerate() {
        if u.to_bits() == v.to_bits() {
            continue;
        }
        differing += 1;
        let d = (u as f64 - v as f64).abs();
        if !d.is_finite() {
            bad = true;
            continue;
        }
        sq += d * d;
        blocks[i / block] = blocks[i / block].max(d);
        if d > max {
            (max, at) = (d, i);
        }
    }
    let (level, peak) = (rms(&a), a.iter().fold(0f32, |m, v| m.max(v.abs())));
    let diff = (sq / a.len().max(1) as f64).sqrt();
    let failed = bad || max >= tol;
    println!("samples {}  ref rms {level:.4e}  ref peak {peak:.4e}  differing {differing}", a.len());
    println!("max abs diff {max:.3e} (frame {}, {:.2} s, {:.2e} of the ref rms)  rms diff {diff:.3e} ({:.1} dB under the ref)", at / frame, at as f64 / RATE as f64, max / level.max(1e-30), 20.0 * (level.max(1e-30) / diff.max(1e-30)).log10());
    let line: Vec<String> = blocks.iter().map(|d| format!("{d:.1e}")).collect();
    println!("max abs diff per block of {block}: {}", line.join(" "));
    println!("RESULT: {} (< {tol:e})", if failed { "FAIL" } else { "PASS" });
    failed as i32
}
