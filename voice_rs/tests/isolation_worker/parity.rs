//! Python reference checks. `capture_python_reference` (ignored) runs today's script and a
//! diagnostic copy of it on the 4 clips and saves hashes, raw f32 bits and verdicts only to
//! `python_reference.json`. The user's voiceprint is never written into the repo.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use leko_voice::audio::{read_wav_pcm, write_wav_16k_mono};
use leko_voice::isolation::isolate_and_verify_speaker;
use leko_voice::isolation::oneshot::ISOLATION_SCRIPT;
use serde_json::{json, Value};

use crate::{git_head, python_path, reference_path, support_dir, turn_input, verdict_of, CLIPS, EXPECTED_VERDICTS};

/// Lines added after anchors in today's script; the math and the output are left as they are.
const DIAG_EDITS: [(&str, &str); 6] = [
    ("import sys, json, wave, numpy as np, alkove\n", "import hashlib, struct\n"),
    (
        "    pcm = np.frombuffer(w.readframes(w.getnframes()), dtype=\"<i2\").astype(np.float32) / 32768.0\n",
        "with wave.open(wav_p, \"rb\") as w:\n    in_sha = hashlib.sha256(w.readframes(w.getnframes())).hexdigest()\n",
    ),
    (
        ".reshape(-1)\n",
        "eng_sha = hashlib.sha256(out.astype(\"<f4\").tobytes()).hexdigest()\n\
f32b = lambda v: struct.unpack(\"<I\", struct.pack(\"<f\", float(v)))[0]\n\
chunk_bits = [f32b(np.sqrt(np.mean(out[i:i+640] ** 2))) for i in range(0, min(out.size, pcm.size), 640)]\n\
gated = []\n\
i16_sha = None\n",
    ),
    ("            out[i:i+640] = 0.0\n", "            gated.append(i // 640)\n"),
    (
        "    i16 = (np.clip(out, -1.0, 1.0) * 32767.0).astype(\"<i2\")\n",
        "    i16_sha = hashlib.sha256(i16.tobytes()).hexdigest()\n",
    ),
    (
        "print(f\"{'MATCH' if matched else 'REJECT'} rms={rms_out:.5f} ratio={ratio:.3f}\")\n",
        "print(\"DIAG \" + json.dumps({\"verdict\": \"MATCH\" if matched else \"REJECT\", \"samples\": int(pcm.size), \
\"out_samples\": int(out.size), \"input_i16_sha256\": in_sha, \"engine_f32_sha256\": eng_sha, \
\"isolated_i16_sha256\": i16_sha, \"rms_in_bits\": f32b(rms_in), \"rms_out_bits\": f32b(rms_out), \
\"ratio_bits\": struct.unpack(\"<Q\", struct.pack(\"<d\", ratio))[0], \"chunk_rms_bits\": chunk_bits, \
\"gated_chunks\": gated, \"voiceprint_file_sha256\": hashlib.sha256(vp_p.read_bytes()).hexdigest()}))\n",
    ),
];

/// numpy's own answers for the verdict math on inputs both sides can build exactly.
const MATH_SCRIPT: &str = r#"import json, struct, sys, numpy as np
f32b = lambda v: struct.unpack("<I", struct.pack("<f", float(v)))[0]
rows = []
for n in json.loads(sys.argv[1]):
    i = np.arange(n, dtype=np.int64)
    x = (((i * 7919 + 13) % 65536) - 32768).astype(np.float32) / np.float32(32768.0)
    rms = float(np.sqrt(np.mean(x * x))) if x.size else 0.0
    rows.append({"n": n, "rms_bits": f32b(rms)})
q = np.array(json.loads(sys.argv[2]), dtype=np.float32)
qi = (np.clip(q, -1.0, 1.0) * 32767.0).astype("<i2")
try:
    import alkove
    alk = getattr(alkove, "__version__", "unknown")
except Exception:
    alk = "missing"
print(json.dumps({"numpy": np.__version__, "alkove": alk, "pairwise": rows, "quantize_in_bits": [f32b(v) for v in q], "quantize_out": [int(v) for v in qi]}))
"#;

/// Lengths for the pairwise-sum check: around the 8-lane and 128-block edges, a gate chunk, clips.
pub const MATH_LENGTHS: [usize; 21] = [0, 1, 7, 8, 9, 15, 16, 17, 127, 128, 129, 136, 255, 256, 257, 640, 1000, 4095, 16000, 48000, 174_413];

/// Values for the 16-bit rounding check, including both clip edges and tiny values.
pub const QUANTIZE_VALUES: [f32; 14] = [-1.5, -1.0, -0.99999, -0.5, -3.0517578e-5, -1e-9, 0.0, 1e-9, 3.0517578e-5, 0.3, 0.5, 0.99999, 1.0, 1.5];

/// Print B: print A with `centers[0].embedding` rotated left by one place, written without the
/// top-level `"voiceprint"` wrapper so the other file shape is covered too.
pub fn write_print_b(print_a: &Path, dir: &Path) -> PathBuf {
    let raw: Value = serde_json::from_slice(&fs::read(print_a).expect("read print A")).expect("parse print A");
    let mut vp = raw.get("voiceprint").cloned().unwrap_or(raw);
    vp["centers"][0]["embedding"].as_array_mut().expect("centers[0].embedding").rotate_left(1);
    let path = dir.join("voiceprint.json");
    fs::write(&path, serde_json::to_vec(&vp).unwrap()).unwrap();
    path
}

fn diag_script() -> String {
    let mut s = ISOLATION_SCRIPT.to_string();
    for (anchor, add) in DIAG_EDITS {
        assert_eq!(s.matches(anchor).count(), 1, "anchor not found once: {anchor}");
        s = s.replace(anchor, &format!("{anchor}{add}"));
    }
    s
}

fn run_python(args: &[&str]) -> String {
    let out = Command::new(python_path()).args(args).output().expect("start talk-venv python");
    assert!(out.status.success(), "python failed: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).to_string()
}

/// One clip through the diagnostic copy and through today's real function; both must agree.
fn capture_clip(name: &str, print: &str, support: &Path, tmp: &Path) -> Value {
    let (input, gain) = turn_input(name);
    let wav = tmp.join(format!("{name}-{print}.wav"));
    write_wav_16k_mono(&wav, &input).unwrap();
    let vp = support.join("voiceprint.json");
    let text = run_python(&["-c", &diag_script(), wav.to_str().unwrap(), vp.to_str().unwrap()]);
    let line = text.lines().find_map(|l| l.strip_prefix("DIAG ")).expect("no DIAG line");
    let mut diag: Value = serde_json::from_str(line).unwrap();

    let mut today = input.clone();
    let ok = isolate_and_verify_speaker(&mut today, support);
    let verdict = verdict_of(ok, &input, &today);
    assert_eq!(diag["verdict"], verdict, "{name}/{print}: diagnostic copy and today's script disagree");
    if verdict == "MATCH" {
        let (diag_out, _) = read_wav_pcm(&wav).unwrap();
        assert!(diag_out == today, "{name}/{print}: diagnostic audio differs from today's script");
    }
    diag["name"] = json!(name);
    diag["print"] = json!(print);
    diag["gain_bits"] = json!(gain.to_bits());
    diag
}

#[test]
#[ignore = "writes python_reference.json; needs talk-venv Python and the user's voiceprint.json"]
fn capture_python_reference() {
    let support = support_dir();
    assert!(support.join("voiceprint.json").is_file(), "needs the user's voiceprint.json");
    let tmp = tempfile::tempdir().unwrap();
    let mut clips: Vec<Value> = CLIPS.iter().map(|name| capture_clip(name, "A", &support, tmp.path())).collect();
    let verdicts: Vec<&str> = clips.iter().map(|c| c["verdict"].as_str().unwrap()).collect();
    assert_eq!(verdicts, EXPECTED_VERDICTS, "print A verdicts changed");

    let b_dir = tmp.path().join("print-b");
    fs::create_dir_all(&b_dir).unwrap();
    write_print_b(&support.join("voiceprint.json"), &b_dir);
    clips.push(capture_clip("01-short", "B", &b_dir, tmp.path()));

    let lengths = serde_json::to_string(&MATH_LENGTHS).unwrap();
    let values = serde_json::to_string(&QUANTIZE_VALUES.map(f64::from)).unwrap();
    let math: Value = serde_json::from_str(run_python(&["-c", MATH_SCRIPT, &lengths, &values]).trim()).unwrap();
    let doc = json!({
        "about": "Today's talk-venv Python isolation on the 4 probe clips after normalize_quiet_speech. Hashes, raw f32 bits and verdicts only; no audio and no voiceprint values.",
        "commit": git_head(),
        "numpy": math["numpy"],
        "alkove": math["alkove"],
        "print_b": "print A with centers[0].embedding rotated left by one place, written without the voiceprint wrapper",
        "clips": clips,
        "math": {"pairwise": math["pairwise"], "quantize_in_bits": math["quantize_in_bits"], "quantize_out": math["quantize_out"]},
    });
    fs::write(reference_path(), serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap();
    for c in doc["clips"].as_array().unwrap() {
        println!("{} print {}: {} isolated {}", c["name"], c["print"], c["verdict"], c["isolated_i16_sha256"]);
    }
}
