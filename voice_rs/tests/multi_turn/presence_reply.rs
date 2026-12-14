//! A reply that settles a turn before the router is asked is spoken once and returned as the
//! turn's speech, so the pill gets a reply card for it like for any other reply.

use leko_voice::dialog::spec;

use crate::scripted_router::Thread;

/// AC-015: "a presence reply is spoken and carded like any reply"
#[test]
fn a_presence_reply_is_spoken_and_carded_like_any_reply() {
    let presence = spec::default_spec().lists["general.presence"].clone();
    for text in ["Hello, is anyone there?", "hello is anyone there"] {
        let mut thread = Thread::open();
        let result = thread.turn(text);
        let speech = result.speech.clone().unwrap_or_else(|| panic!("{text}: no speech, so no reply card"));
        assert!(presence.contains(&speech), "{text}: {speech}");
        let said = thread.said.lock().unwrap().clone();
        assert_eq!(said, vec![speech.clone()], "{text}: spoken exactly once");
        assert_eq!(thread.ctx.last_assistant_reply, speech, "{text}: kept as the last reply");
    }

    // A reply from before the router that opens a question is spoken once and returned too.
    let mut thread = Thread::open();
    let result = thread.turn("What targets can I pick from?");
    assert_eq!(result.speech.as_deref(), Some(spec::say("terms.target_kinds_info", &[]).as_str()));
    assert_eq!(thread.said.lock().unwrap().len(), 1, "spoken once");
    println!("a presence reply is spoken and carded like any reply: ok");
}
