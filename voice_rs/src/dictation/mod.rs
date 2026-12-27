//! Kroko speech-to-text for push-to-talk turns.
//! `persistent` keeps one `leko-voice --stt-worker` child (`worker_main`, over the pure Rust
//! `msi-kroko-stt` crate) loaded between turns, with `idle_gate` killing it after an idle timeout
//! (`idle_settings`). A failed worker falls back to a one-turn child; `kroko_model_file` finds
//! and vets the `.krokom` model. Before any of that, `speech_ms` tells whether a recording holds
//! speech at all: room noise and lone clicks never reach Kroko. `log_clock` and `decode_line`
//! put the clock time and the decode times in the log, so a slow turn shows where the time went.

pub mod idle_gate;
pub mod idle_settings;
pub mod kroko_model_file;
pub mod persistent;
pub mod worker_main;

/// A 20 ms frame at 16 kHz, the frame RMS that counts as speech, and the least speech a turn
/// needs. Room noise in the lab clips sits under 0.002 RMS; the quietest of the 80 solo takes
/// has 200 ms of frames at 0.004 or more.
pub const SPEECH_FRAME: usize = 320;
pub const SPEECH_RMS: f32 = 0.004;
pub const MIN_SPEECH_MS: u32 = 120;

/// The sum the speech levels were tuned with: 8 lanes, blocks of 128, halves above that.
fn pairwise_sum(x: &[f32]) -> f32 {
    let n = x.len();
    if n < 8 {
        x.iter().fold(0.0f32, |sum, &v| sum + v)
    } else if n <= 128 {
        let mut r = [0.0f32; 8];
        r.copy_from_slice(&x[..8]);
        let whole = n - n % 8;
        for chunk in x[8..whole].chunks_exact(8) {
            for (lane, &v) in r.iter_mut().zip(chunk) {
                *lane += v;
            }
        }
        let lanes = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        x[whole..].iter().fold(lanes, |sum, &v| sum + v)
    } else {
        let mut half = n / 2;
        half -= half % 8;
        pairwise_sum(&x[..half]) + pairwise_sum(&x[half..])
    }
}

/// Root mean square in float32, 0 for no samples.
fn rms(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    let squares: Vec<f32> = x.iter().map(|v| v * v).collect();
    ((f64::from(pairwise_sum(&squares)) / x.len() as f64) as f32).sqrt()
}

/// Milliseconds of the raw recording (before the quiet speech gain) loud enough to be speech.
pub fn speech_ms(raw: &[f32]) -> u32 {
    let loud = raw.chunks_exact(SPEECH_FRAME).filter(|f| rms(f) >= SPEECH_RMS).count();
    (loud * 20) as u32
}

/// False for a recording of room noise or a lone click: such a turn is dropped before the gain
/// and Kroko, so it can neither type nor send a made-up word.
pub fn has_speech(raw: &[f32]) -> bool {
    speech_ms(raw) >= MIN_SPEECH_MS
}

/// The local clock time for a log line, to the millisecond (`14:03:07.412`), so a line can be set
/// beside the line before it and beside what the user saw.
pub fn log_clock() -> String {
    clock_text(chrono::Local::now().time())
}

fn clock_text(time: chrono::NaiveTime) -> String {
    time.format("%H:%M:%S%.3f").to_string()
}

/// The log line for one decode. `wall_ms` is the whole wait as the voice program saw it and
/// `worker_ms` is the model's own time: a gap between the two is time spent waiting for a core.
/// It holds times only, never the words.
pub fn decode_line(wall_ms: u128, reply: &serde_json::Value) -> String {
    let worker_ms = reply.get("decode_ms").and_then(serde_json::Value::as_u64).map_or("?".to_string(), |ms| ms.to_string());
    format!("[stt] decode at={} wall_ms={wall_ms} worker_ms={worker_ms}", log_clock())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without the clock time and both decode times a slow dictation leaves no trace of where
    /// the time went.
    #[test]
    fn a_decode_line_holds_the_clock_time_and_both_times_but_never_the_words() {
        let early = chrono::NaiveTime::from_hms_milli_opt(3, 7, 9, 41).unwrap();
        assert_eq!(clock_text(early), "03:07:09.041");
        assert_eq!(log_clock().len(), 12, "hours, minutes, seconds and milliseconds");

        let line = decode_line(5344, &serde_json::json!({"text": "made up words", "decode_ms": 212}));
        assert!(line.starts_with("[stt] decode at=") && line.ends_with(" wall_ms=5344 worker_ms=212"), "{line}");
        assert!(!line.contains("made"), "the words stay out of the log: {line}");
        assert!(decode_line(7, &serde_json::json!({"text": ""})).ends_with(" wall_ms=7 worker_ms=?"), "a reply with no time still logs");
    }

    fn tone(amp: f32, samples: usize) -> Vec<f32> {
        (0..samples).map(|n| amp * (n as f32 * 0.35).sin()).collect()
    }

    #[test]
    fn a_turn_of_room_noise_or_a_lone_click_has_no_speech() {
        assert_eq!(speech_ms(&[]), 0);
        assert!(!has_speech(&vec![0.0; 16_000]));
        // The loudest silent hold in the live log peaked at 0.0036.
        for peak in [0.0007, 0.0036] {
            assert_eq!(speech_ms(&tone(peak, 16_000)), 0, "noise at peak {peak}");
        }
        let mut click = tone(0.0007, 16_000);
        click[3_840..4_160].copy_from_slice(&tone(0.3, 320));
        assert_eq!(speech_ms(&click), 20);
        assert!(!has_speech(&click), "one loud click is not speech");
        println!("a turn of room noise or a lone click has no speech: ok");
    }

    #[test]
    fn a_short_spoken_word_has_speech() {
        let mut word = tone(0.0007, 8_000);
        word[1_920..4_480].copy_from_slice(&tone(0.02, 2_560));
        assert_eq!(speech_ms(&word), 160);
        assert!(has_speech(&word));
        assert!(has_speech(&tone(0.006, 8_000)), "quiet speech just over the floor counts");
        println!("a short spoken word has speech: ok");
    }
}
