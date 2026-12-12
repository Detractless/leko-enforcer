//! AC-015..AC-021: the enrollment ring, seeding, refresh safety, atomic files, first turns,
//! broken files and the old Python voiceprint. Every file is written in a temp folder.

use std::fs;
use std::path::Path;

use leko_voice::audio::read_wav_pcm;
use leko_voice::isolation::alkove_files::read_voiceprint;
use leko_voice::isolation::speaker_gate::focus_files::{load_pair, PRINT_FILE, SAMPLE_FILE};
use leko_voice::isolation::speaker_gate::gate::SpeakerGate;
use leko_voice::isolation::speaker_gate::turn_blend::gained;
use leko_voice::isolation::speaker_gate::turn_engine::TurnEngine;
use leko_voice::isolation::verdict::quantize;
use leko_voice::speaker_enrollment::refresh::promote;
use leko_voice::speaker_enrollment::ring::{check, text_is_enrollable, Mode, Ring, TurnFacts, TAKE};
use leko_voice::speaker_enrollment::store::{print_json, read_count, stage_pair};
use leko_voice::speaker_enrollment::{Enrollment, Offer};
use serde_json::{json, Value};

use crate::lab_clips::{competing_turns, gained as gain_turn, models, rms, seed_support_dir, solo_turns};

fn facts(mode: Mode) -> TurnFacts {
    TurnFacts { pcm: vec![0.1; TAKE], raw_rms: 0.01, lenient: true, ratio: 0.9, text_ok: true, mode }
}

fn gate(models: &alkove_core::Models) -> SpeakerGate {
    SpeakerGate::new(models.timbre.as_ref().expect("timbre")).expect("gate")
}

fn bytes(dir: &Path, name: &str) -> Vec<u8> {
    fs::read(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// User speech of `count` solo turns starting at `from`, 1.5 s each, at the product gain.
fn user_speech(from: usize, count: usize) -> Vec<f32> {
    solo_turns().iter().skip(from).take(count).flat_map(|t| gain_turn(&t.pcm).0.into_iter().take(24_000)).collect()
}

fn other_speech() -> Vec<f32> {
    let clips = competing_turns().into_iter().filter(|t| t.bucket == "other_only");
    let speech: Vec<f32> = clips.flat_map(|t| gain_turn(&t.pcm).0).collect();
    assert!(speech.len() >= 48_000);
    speech
}

#[test]
fn only_clean_solo_turns_enter_the_enrollment_ring() {
    assert!(check(&facts(Mode::WithSample)).is_ok());
    let cases: [(&str, Box<dyn Fn(&mut TurnFacts)>); 7] = [
        ("not lenient", Box::new(|f| f.lenient = false)),
        ("ratio 0.79 with a sample", Box::new(|f| f.ratio = 0.79)),
        ("under 1.5 s", Box::new(|f| f.pcm.truncate(TAKE - 1))),
        ("rms 0.0019", Box::new(|f| f.raw_rms = 0.0019)),
        ("no real words", Box::new(|f| f.text_ok = false)),
        ("empty turn", Box::new(|f| f.pcm.clear())),
        ("ratio 0", Box::new(|f| f.ratio = 0.0)),
    ];
    for (name, change) in cases {
        let mut f = facts(Mode::WithSample);
        change(&mut f);
        assert!(check(&f).is_err(), "{name} must be kept out");
    }
    let mut print_only = facts(Mode::PrintOnly);
    print_only.ratio = 0.54;
    assert!(check(&print_only).is_err(), "0.54 is under the print only bar");
    print_only.ratio = 0.55;
    assert!(check(&print_only).is_ok(), "0.55 meets the print only bar");
    let mut fresh = facts(Mode::NoPrint);
    fresh.ratio = 0.0;
    assert!(check(&fresh).is_ok(), "a fresh install has no split ratio check");
    for (text, ok) in [("", false), ("um", false), ("Uh.", false), ("yes", true), ("open youtube", true), ("um okay", true)] {
        assert_eq!(text_is_enrollable(text), ok, "text {text:?}");
    }
    let models = models();
    let mut g = gate(&models);
    let dir = tempfile::tempdir().unwrap();
    let mut enroll = Enrollment::new(dir.path().to_path_buf());
    let mut bad = facts(Mode::NoPrint);
    bad.text_ok = false;
    assert!(matches!(enroll.offer(&mut g, None, &bad), Offer::Skipped(_)));
    assert_eq!(enroll.count(), 0, "a skipped turn is not counted");
    let mut ring = Ring::default();
    for _ in 0..6 {
        ring.push(&vec![0.1; 40_000]);
    }
    assert_eq!((ring.turns(), ring.speech().len(), ring.recent_len()), (4, 4 * TAKE, 6));
    println!("only clean solo turns enter the enrollment ring: ok");
}

#[test]
fn three_accepted_turns_seed_the_voice_sample_and_voiceprint() {
    let models = models();
    let dir = tempfile::tempdir().unwrap();
    let mut g = gate(&models);
    let mut enroll = Enrollment::new(dir.path().to_path_buf());
    let turns: Vec<_> = solo_turns().into_iter().filter(|t| t.pcm.len() >= TAKE).take(3).collect();
    for (i, t) in turns.iter().enumerate() {
        let (pcm, _) = gain_turn(&t.pcm);
        let f = TurnFacts { raw_rms: rms(&t.pcm), pcm, lenient: true, ratio: 1.0, text_ok: true, mode: Mode::NoPrint };
        let offer = enroll.offer(&mut g, None, &f);
        let want = if i == 2 { Offer::Seeded } else { Offer::Accepted };
        assert_eq!(offer, want, "turn {i}");
        assert_eq!(dir.path().join(PRINT_FILE).exists(), i == 2, "files appear only at the third turn");
    }
    let (sample, rate) = read_wav_pcm(&dir.path().join(SAMPLE_FILE)).expect("sample");
    assert_eq!((sample.len(), rate), (48_000, 16_000));
    let wav = bytes(dir.path(), SAMPLE_FILE);
    assert_eq!((u16::from_le_bytes([wav[22], wav[23]]), u16::from_le_bytes([wav[34], wav[35]])), (1, 16), "mono, 16-bit");
    let doc: Value = serde_json::from_slice(&bytes(dir.path(), PRINT_FILE)).expect("json");
    assert_eq!((doc["source"].as_str(), doc["count"].as_u64(), doc["window"].as_u64()), (Some("auto"), Some(3), Some(20)));
    assert!(doc["voiceprint"]["centers"][0]["embedding"].is_array(), "the print is in today's wrapper");
    let pair = load_pair(dir.path());
    let focus = models.focus.as_ref().unwrap();
    let mut f = alkove_core::Focus::new(focus).expect("focus");
    assert!(alkove_core::fp::exact(|| f.set_sample(pair.sample.as_deref(), false)), "Focus must take the sample");
    println!("three accepted turns seed the voice sample and voiceprint: ok");
}

#[test]
fn a_candidate_print_from_another_voice_is_refused() {
    let models = models();
    let dir = tempfile::tempdir().unwrap();
    seed_support_dir(&models, dir.path());
    let mut g = gate(&models);
    let current = read_voiceprint(&dir.path().join(PRINT_FILE)).expect("print");
    let recent_owned: Vec<Vec<f32>> = solo_turns().iter().skip(30).take(20).map(|t| gain_turn(&t.pcm).0).collect();
    let recent: Vec<&[f32]> = recent_owned.iter().map(Vec::as_slice).collect();
    let (before_print, before_sample) = (bytes(dir.path(), PRINT_FILE), bytes(dir.path(), SAMPLE_FILE));
    let stranger = other_speech();
    let bad = g.embed(&stranger).expect("embed");
    let sample = &stranger[stranger.len() - 48_000..];
    let refused = promote(dir.path(), &mut g, &current, (&bad, sample), &recent, 23);
    assert!(refused.is_err(), "another voice must not take over the print");
    assert_eq!(bytes(dir.path(), PRINT_FILE), before_print, "voiceprint.json changed");
    assert_eq!(bytes(dir.path(), SAMPLE_FILE), before_sample, "voice_sample.wav changed");
    let names: Vec<_> = fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert!(names.iter().all(|n| !n.ends_with(".prev") && !n.ends_with(".tmp")), "a refusal writes nothing: {names:?}");
    let mine = user_speech(40, 4);
    let good = g.embed(&mine).expect("embed");
    promote(dir.path(), &mut g, &current, (&good, &mine[mine.len() - 48_000..]), &recent, 23).expect("the user's own candidate is promoted");
    assert_ne!(bytes(dir.path(), PRINT_FILE), before_print, "a safe candidate replaces the print");
    assert_eq!(read_count(dir.path()), 23);
    println!("a candidate print from another voice is refused: ok");
}

#[test]
fn the_sample_and_print_are_replaced_atomically_with_prev_copies() {
    let models = models();
    let dir = tempfile::tempdir().unwrap();
    seed_support_dir(&models, dir.path());
    let (old_print, old_sample) = (bytes(dir.path(), PRINT_FILE), bytes(dir.path(), SAMPLE_FILE));
    let mine = user_speech(50, 4);
    let new_sample = &mine[mine.len() - 48_000..];
    let new_print = print_json(&gate(&models).embed(&mine).expect("embed"), 7);
    let staged = stage_pair(dir.path(), new_sample, &new_print).expect("stage");
    assert_eq!(bytes(dir.path(), PRINT_FILE), old_print, "staging leaves the live print alone");
    assert_eq!(bytes(dir.path(), SAMPLE_FILE), old_sample, "staging leaves the live sample alone");
    assert_eq!(bytes(dir.path(), "voiceprint.json.prev"), old_print);
    assert_eq!(bytes(dir.path(), "voice_sample.wav.prev"), old_sample);
    staged.commit_sample().expect("sample rename");
    let crashed = load_pair(dir.path());
    assert!(crashed.print.is_some() && crashed.sample.is_some(), "a crash between the two renames leaves a readable pair");
    assert_ne!(bytes(dir.path(), SAMPLE_FILE), old_sample);
    assert_eq!(bytes(dir.path(), PRINT_FILE), old_print);
    staged.commit_print().expect("print rename");
    assert_eq!(read_count(dir.path()), 7);
    assert_eq!(bytes(dir.path(), "voiceprint.json.prev"), old_print, "the replaced print is kept as .prev");
    let names: Vec<_> = fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert!(names.iter().all(|n| !n.ends_with(".tmp")), "no temp file is left: {names:?}");
    println!("the sample and print are replaced atomically with prev copies: ok");
}

#[test]
fn first_turns_before_a_voice_sample_exists_use_the_current_print() {
    let models = models();
    let dir = tempfile::tempdir().unwrap();
    seed_support_dir(&models, dir.path());
    fs::remove_file(dir.path().join(SAMPLE_FILE)).unwrap();
    let solo = solo_turns();
    let mut e = TurnEngine::new(&models, dir.path().to_path_buf()).expect("engine");
    e.begin();
    let line = e.end(&solo[5].pcm, 1.0).line;
    assert!(line.contains("mode=print") && line.contains("gate=same score="), "a print without a sample still splits and gates: {line}");
    let other = competing_turns().into_iter().find(|t| t.bucket == "other_only").unwrap();
    e.begin();
    assert!(e.end(&other.pcm, 1.0).line.contains("gate="), "another voice is gated on the print too");
    let empty = tempfile::tempdir().unwrap();
    let mut fresh = TurnEngine::new(&models, empty.path().to_path_buf()).expect("engine");
    fresh.begin();
    let input = &solo[6].pcm;
    let r = fresh.end(input, 1.0);
    assert!(r.line.contains("gate=none") && r.line.contains("mode=none"), "{}", r.line);
    assert_eq!(r.audio, quantize(&gained(input, 1.0)), "no print: the turn passes unsplit and ungated");
    assert!(fresh.set_text(true).is_some());
    let long: Vec<_> = solo.iter().filter(|t| t.pcm.len() >= TAKE && rms(&t.pcm) >= 0.002).skip(1).take(3).collect();
    let mut offers = Vec::new();
    for t in long {
        fresh.begin();
        fresh.end(&t.pcm, 1.0);
        offers.push(fresh.set_text(true).expect("offer"));
        if offers.last() == Some(&Offer::Seeded) {
            break;
        }
    }
    assert_eq!(offers.last(), Some(&Offer::Seeded), "a fresh install seeds from clean turns, no speaker check: {offers:?}");
    assert!(empty.path().join(PRINT_FILE).is_file() && empty.path().join(SAMPLE_FILE).is_file());
    println!("first turns before a voice sample exists use the current print: ok");
}

#[test]
fn a_broken_print_or_sample_is_reported_and_kept_as_bad() {
    let models = models();
    let good = tempfile::tempdir().unwrap();
    seed_support_dir(&models, good.path());
    let (print, sample) = (bytes(good.path(), PRINT_FILE), bytes(good.path(), SAMPLE_FILE));
    let mut wrong: Value = serde_json::from_slice(&print).unwrap();
    wrong["voiceprint"]["model"] = json!("alkove-timbre-0-not-this-one");
    let print_cases: [(&str, Vec<u8>); 3] =
        [("empty", Vec::new()), ("cut off", print[..print.len() / 2].to_vec()), ("wrong model", serde_json::to_vec(&wrong).unwrap())];
    for (name, broken) in print_cases {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(PRINT_FILE), &broken).unwrap();
        let pair = load_pair(dir.path());
        assert!(pair.print.is_none(), "{name} print is treated as missing");
        assert!(!dir.path().join(PRINT_FILE).exists(), "{name} print is moved aside");
        assert_eq!(bytes(dir.path(), "voiceprint.json.bad"), broken, "{name} print is kept as .bad");
        seed_support_dir(&models, dir.path());
        assert_eq!(bytes(dir.path(), "voiceprint.json.bad"), broken, "{name}: seeding never overwrites the .bad copy");
        assert!(load_pair(dir.path()).print.is_some());
    }
    let sample_cases: [(&str, Vec<u8>); 3] =
        [("empty", Vec::new()), ("cut off", sample[..1_000].to_vec()), ("wrong length", sample[..sample.len() / 2].to_vec())];
    for (name, broken) in sample_cases {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(PRINT_FILE), &print).unwrap();
        fs::write(dir.path().join(SAMPLE_FILE), &broken).unwrap();
        let pair = load_pair(dir.path());
        assert!(pair.print.is_some() && pair.sample.is_none(), "{name} sample is treated as missing, the print stays");
        assert_eq!(bytes(dir.path(), "voice_sample.wav.bad"), broken, "{name} sample is kept as .bad");
        assert!(!dir.path().join(SAMPLE_FILE).exists());
    }
    println!("a broken print or sample is reported and kept as bad: ok");
}

#[test]
fn the_voiceprint_written_by_the_old_python_store_still_loads() {
    let models = models();
    let print = gate(&models).embed(&user_speech(0, 3)).expect("embed");
    let inner: Value = serde_json::from_str(&alkove_native::json::stringify(&print.to_value())).unwrap();
    let old = json!({"source": "auto", "count": 57, "window": 20, "voiceprint": inner});
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(PRINT_FILE), serde_json::to_vec(&old).unwrap()).unwrap();
    let loaded = read_voiceprint(&dir.path().join(PRINT_FILE)).expect("the old file loads");
    let close = loaded.centers[0].embedding.iter().zip(&print.centers[0].embedding).all(|(a, b)| (a - b).abs() < 1e-4);
    assert!(close && loaded.centers[0].embedding.len() == print.centers[0].embedding.len(), "the embedding changed on load");
    assert_eq!(read_count(dir.path()), 57);
    let mut e = TurnEngine::new(&models, dir.path().to_path_buf()).expect("engine");
    e.begin();
    let line = e.end(&solo_turns()[7].pcm, 1.0).line;
    assert!(line.contains("gate=same") && line.contains("mode=print"), "the old print gates the turn: {line}");
    assert!(dir.path().join(PRINT_FILE).is_file(), "an old file is not set aside");
    let live = Path::new(&std::env::var("HOME").unwrap()).join("Library/Application Support/Leko").join(PRINT_FILE);
    if live.is_file() {
        read_voiceprint(&live).expect("the live voiceprint.json loads (read only)");
    }
    println!("the voiceprint written by the old python store still loads: ok");
}
