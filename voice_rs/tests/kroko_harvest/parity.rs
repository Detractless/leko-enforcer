//! Kroko transcripts of the corpus clips against the recorded sherpa transcripts.

use std::fs;
use std::path::PathBuf;

use leko_voice::audio::read_wav_pcm;
use leko_voice::workers::{KrokoSttWorker, SttBackend};
use serde_json::Value;

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The tracked copy of the sherpa transcripts recorded before the swap.
fn baseline() -> Value {
    let path = manifest().join("tests/kroko_harvest/baseline-transcripts.json");
    serde_json::from_slice(&fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).expect("baseline json")
}

#[test]
fn kroko_matches_the_recorded_sherpa_transcripts_byte_for_byte() {
    println!("kroko matches the recorded sherpa transcripts byte for byte");
    std::env::set_var("LEKO_STT_WORKER_CMD", env!("CARGO_BIN_EXE_leko-voice"));
    let want = baseline();
    let corpus = manifest().parent().unwrap().join("tests/fixtures/dictation-corpus");
    let stt = KrokoSttWorker::default();
    assert!(
        stt.kroko_model_dir.join("kroko-asr-xl-en.krokom").is_file(),
        "set LEKO_KROKO_MODEL_DIR to the folder holding kroko-asr-xl-en.krokom (looked in {})",
        stt.kroko_model_dir.display()
    );
    // Engine parity is checked on the clip as recorded. The worker adds a 250 ms pad (33ce62a), and
    // stt_persistent_worker checks that the worker matches the engine on that padded clip.
    let model = msi_kroko_stt::open(&stt.kroko_model_dir.join("kroko-asr-xl-en.krokom")).expect("open krokom");
    let mut checked = Vec::new();
    for key in want.as_object().unwrap().keys() {
        let pcm = if key == "clip-03s.wav" {
            read_wav_pcm(&corpus.join("01-short.wav")).expect("01-short.wav").0[..48_000].to_vec()
        } else {
            read_wav_pcm(&corpus.join(key)).unwrap_or_else(|e| panic!("{key}: {e}")).0
        };
        let got = model.transcribe(&pcm).text.trim().to_string();
        stt.transcribe_primary(&pcm).unwrap_or_else(|e| panic!("{key}: {e}"));
        assert!(stt.is_loaded(), "{key}: the persistent worker was not used");
        let expected = want[key.as_str()].as_str().or_else(|| want[key.as_str()]["text"].as_str()).unwrap_or_else(|| panic!("{key}: no text in baseline"));
        assert_eq!(got.as_bytes(), expected.trim().as_bytes(), "{key}: transcript differs from the recorded sherpa text");
        checked.push(key.clone());
    }
    assert_eq!(checked.len(), 4, "all four recorded clips must be checked: {checked:?}");
    // Empty and all-silent clips give an exact empty string without decoding (the model alone says "Mm.").
    assert_eq!(stt.transcribe_primary(&[]).expect("empty"), "");
    assert_eq!(stt.transcribe_primary(&[0.0; 16_000]).expect("zeros"), "");
    assert_eq!(stt.transcribe_primary(&[1e-4; 16_000]).expect("at the threshold"), "");
    assert_eq!(stt.transcribe_primary(&[-5e-5; 16_000]).expect("below the threshold"), "");
    stt.unload();
}
