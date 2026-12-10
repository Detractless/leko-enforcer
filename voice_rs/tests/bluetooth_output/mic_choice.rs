//! AC-001 and AC-002: which mic a press records from.

use crate::{device, headset, laptop, setup, warmer, BOTH_ON, LAPTOP_MIC};
use leko_voice::bluetooth_output::device_lookup::Snapshot;
use leko_voice::bluetooth_output::mic_choice::{choose_mic, open_named_input};
use leko_voice::bluetooth_output::warm_window::Timing;

/// "the built in mic is used only when one bluetooth headset is both mic and speaker"
#[test]
fn the_built_in_mic_is_used_only_when_one_bluetooth_headset_is_both_mic_and_speaker() {
    // The one setup that forces call mode: classic Bluetooth, and Bluetooth LE.
    assert_eq!(choose_mic(&headset()).as_deref(), Some(LAPTOP_MIC));
    let le_headset = setup(device("Buds LE", b"blea"), device("Buds LE", b"blea"));
    assert_eq!(choose_mic(&le_headset).as_deref(), Some(LAPTOP_MIC));

    // Every other setup keeps the system default mic.
    let keep_default = [
        ("laptop mic and laptop speakers", laptop()),
        ("headset mic, laptop speakers", setup(device("Buds", b"blue"), device("MacBook Air Speakers", b"bltn"))),
        ("laptop mic, Bluetooth speaker", setup(device(LAPTOP_MIC, b"bltn"), device("Kitchen Speaker", b"blue"))),
        ("two different Bluetooth devices", setup(device("Desk Mic", b"blue"), device("Kitchen Speaker", b"blue"))),
        ("USB mic, USB speakers", setup(device("USB Mic", b"usb "), device("USB Speakers", b"usb "))),
        ("USB mic, Bluetooth speaker", setup(device("USB Mic", b"usb "), device("Kitchen Speaker", b"blea"))),
        ("wired headset with the same name on both sides", setup(device("Headset", b"usb "), device("Headset", b"usb "))),
    ];
    for (what, seen) in keep_default {
        assert_eq!(choose_mic(&seen), None, "{what}: the default mic must be kept");
    }

    // The press stores the pick, and the next press replaces it.
    let (w, audio, _) = warmer(headset(), BOTH_ON, Timing::LIVE);
    assert_eq!(w.press_mic(), None, "nothing is picked before a press");
    w.press();
    assert_eq!(w.press_mic().as_deref(), Some(LAPTOP_MIC));
    w.settle();
    audio.now_sees(laptop());
    w.press();
    assert_eq!(w.press_mic(), None, "a later press on the laptop goes back to the default mic");
    println!("the built in mic is used only when one bluetooth headset is both mic and speaker: ok");
}

/// "with no built in mic or an unreadable device list the default mic is kept"
#[test]
fn with_no_built_in_mic_or_an_unreadable_device_list_the_default_mic_is_kept() {
    // Lid closed: the headset is the only mic.
    let mut lid_closed = headset();
    lid_closed.inputs.retain(|d| d.name != LAPTOP_MIC);
    assert_eq!(choose_mic(&lid_closed), None);

    // The device list could not be read at all, or only partly.
    assert_eq!(choose_mic(&Snapshot::default()), None);
    let mut no_list = headset();
    no_list.inputs.clear();
    assert_eq!(choose_mic(&no_list), None);
    let mut no_default_mic = headset();
    no_default_mic.default_input = None;
    assert_eq!(choose_mic(&no_default_mic), None);
    let mut no_default_speaker = headset();
    no_default_speaker.default_output = None;
    assert_eq!(choose_mic(&no_default_speaker), None);

    // A picked mic that is not there (unplugged since the check) cannot be opened by name.
    assert!(open_named_input("no mic has this name 7f3a").is_none());

    // The recorder then falls back: the picked mic is tried first, the default mic after it,
    // and the default mic is still the last word, so a press is never left without a mic.
    let source = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/audio.rs")).unwrap();
    let start = &source[source.find("pub fn start<F>").unwrap()..source.find("fn start_on<F>").unwrap()];
    let picked = start.find("press_mic()").expect("the recorder asks which mic the press picked");
    let fallback = start.find("default_input_device()").expect("the recorder keeps the default mic as fallback");
    assert!(picked < fallback, "the default mic must come after the picked mic");
    assert!(start.contains("Self::start_on(device, Arc::clone(&cb)).ok()"), "a picked mic that fails to open must not end the press");
    assert!(start.trim_end().ends_with("Self::start_on(device, cb)\n    }"), "the default mic is the last step of start");
    println!("with no built in mic or an unreadable device list the default mic is kept: ok");
}
