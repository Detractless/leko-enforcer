//! The pill rests as soon as speech ends, even while the reply card stays open. `hold_spoken`
//! keeps the card open for its dismiss fade, but no longer holds the pill at "speaking".

use super::Controller;

impl Controller {
    /// The look the pill draws: the live state, never held at "speaking" by an open card.
    pub fn visual_state(&self) -> &str { &self.state }
}

#[cfg(test)]
mod tests {
use super::super::*;
use serde_json::json;

/// A `transcript` event fills the box: no bubble, no state change, nothing posted.
#[test]
fn a_transcript_event_fills_the_box_without_a_bubble_or_a_post() {
    let mut c = Controller::new(false);
    c.handle_message(&json!({"type": "reply_card", "text": "Hi"}), 1000.0);
    c.take_posts();
    let (state, turns) = (c.state.clone(), c.thread.turns.len());
    c.handle_message(&json!({"type": "transcript", "text": "open the pod bay doors"}), 1100.0);
    c.handle_message(&json!({"type": "transcript", "text": ""}), 1110.0);
    assert_eq!(c.footer.pending_text, "open the pod bay doors", "the words wait for the box");
    assert!(c.take_posts().is_empty(), "nothing is posted");
    assert!(!c.card.thinking && (c.state.clone(), c.thread.turns.len()) == (state, turns), "no thinking bubble, no new turn");
}

/// AC-014: "the pill stops animating when speech ends and the card stays open"
#[test]
fn the_pill_stops_animating_when_speech_ends_and_the_card_stays_open() {
    let mut c = Controller::new(false);
    c.handle_message(&json!({"state": "speaking"}), 1000.0);
    c.handle_message(&json!({"type": "reply_card", "text": "Here is the answer."}), 1010.0);
    assert!(c.card.active, "the card opens with the reply");
    assert!(c.animating(), "the pill animates while she speaks");
    c.handle_message(&json!({"state": "idle"}), 2000.0);
    c.advance(2100.0);
    assert!(c.card.active, "the card stays open after speech");
    assert!(c.card.speech_done);
    assert_eq!(c.visual_state(), "idle", "the pill rests");
    assert!(!c.animating(), "no 30 fps animation once speech ends");
    assert_eq!(c.size(), (54.0, 16.0));
    assert_eq!(c.bar_count(), 0);
    // The dismiss fade still works: the card fades for 300 ms, then the dismiss goes out.
    c.take_posts();
    c.handle_message(&json!({"type": "card_dismiss"}), 3000.0);
    assert!(c.card.fading, "the card fades out");
    assert_eq!(c.next_deadline(), Some(3300.0));
    c.advance(3300.0);
    assert!(c.take_posts().iter().any(|p| p == "card_dismiss"));
    println!("the pill stops animating when speech ends and the card stays open: ok");
}

#[test]
fn the_native_pill_flashes_the_same_for_blocked_and_enforced() {
    let shown = |state: &str| {
        let mut c = Controller::new(false);
        c.handle_message(&json!({"state": state, "rule_name": "Study"}), 1000.0);
        (c.state.clone(), c.size(), c.label())
    };
    assert_eq!(shown("blocked"), shown("enforced"));
    assert_eq!(shown("enforced"), ("blocked".to_string(), (92.0, 28.0), "Study is on".to_string()));
}

#[test]
fn a_left_click_on_the_robot_toggles_the_empty_card_and_never_dictates() {
    let mut c = Controller::new(false);
    c.click_down(1000.0);
    c.pointer_up(1050.0);
    assert!(c.card.active && c.card.visible(), "the first click opens a card with no turn");
    assert!(c.thread.turns.is_empty() && !c.card.has_query && !c.card.thinking);
    assert_eq!(c.state, "idle");
    c.click_down(2000.0);
    assert!(!c.card.active, "the second click closes it");
    let posts = c.take_posts();
    assert!(!posts.iter().any(|p| p == "ptt_start" || p == "ptt_end" || p == "ptt_cancel"), "no dictation: {posts:?}");
}

#[test]
fn reopening_after_a_closed_turn_starts_an_empty_card() {
    let mut c = Controller::new(false);
    c.click_down(1000.0);
    c.handle_message(&json!({"state": "reply_card", "text": "The old answer."}), 1100.0);
    assert!(c.card.has_reply() && !c.card.tokens.is_empty(), "the reply is on the card");
    c.click_down(2000.0);
    assert!(!c.card.active, "the second click closes it");
    c.click_down(3000.0);
    assert!(c.card.active);
    assert!(c.card.body().is_empty() && c.card.tokens.is_empty(), "no old text on the reopened card");
    assert!(c.card.rows.is_empty() && c.card.label.is_none() && c.card.query.is_empty());
    assert!(c.thread.turns.is_empty(), "no earlier turns either");
}

#[test]
fn a_spoken_reply_fades_out_and_never_comes_back_on_reopen() {
    let mut c = Controller::new(false);
    c.handle_message(&json!({"state": "speaking"}), 1000.0);
    c.handle_message(&json!({"type": "reply_card", "text": "The spoken answer."}), 1010.0);
    c.handle_message(&json!({"state": "idle"}), 2000.0);
    c.advance(2100.0);
    c.handle_message(&json!({"type": "card_dismiss"}), 3000.0);
    assert!(c.card.fading, "the spoken card fades out");
    c.click_down(3100.0);
    c.take_posts();
    c.advance(3400.0);
    assert!(c.card.active, "the old fade timer does not close the reopened card");
    assert!(!c.take_posts().iter().any(|p| p == "card_dismiss"));
    assert!(c.card.body().is_empty() && c.card.tokens.is_empty(), "no old text after a reopen mid fade");
    c.click_down(4000.0);
    c.advance(4400.0);
    c.click_down(5000.0);
    assert!(c.card.active && c.card.body().is_empty() && c.thread.turns.is_empty(), "no old text after a full close");
}
}
