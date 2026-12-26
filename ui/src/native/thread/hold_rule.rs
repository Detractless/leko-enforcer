//! The hold rule, decided at the press from what the pill has drawn. Pure: it names the
//! actions to send and what to do with the thread, and the controller carries them out.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// No card is open.
    NoCard,
    /// The first question is still thinking: no reply text is on screen.
    FirstThinking,
    /// Reply text is on screen, speaking, finished or muted.
    Reply,
    /// A follow-up is thinking: the thread already has a reply.
    FollowUp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub posts: &'static [&'static str],
    /// Clear the card and the whole thread.
    pub clear_thread: bool,
    /// Silence the reply that is on screen and let its text finish.
    pub silence: bool,
    /// Take the unanswered follow-up off the thread.
    pub drop_followup: bool,
}

pub fn phase(card_active: bool, card_thinking: bool, earlier_turns: usize) -> Phase {
    match (card_active, card_thinking, earlier_turns > 0) {
        (false, ..) => Phase::NoCard,
        (true, true, false) => Phase::FirstThinking,
        (true, true, true) => Phase::FollowUp,
        (true, false, _) => Phase::Reply,
    }
}

/// `busy` is true when the voice is thinking or speaking with no card open.
pub fn plan(phase: Phase, busy: bool) -> Plan {
    let none = Plan { posts: &["ptt_start"], clear_thread: false, silence: false, drop_followup: false };
    match phase {
        Phase::NoCard if busy => Plan { posts: &["stop", "ptt_start"], ..none },
        Phase::NoCard => none,
        Phase::FirstThinking => Plan { posts: &["stop", "ptt_start"], clear_thread: true, ..none },
        Phase::Reply => Plan { posts: &["hush", "ptt_start"], silence: true, ..none },
        Phase::FollowUp => Plan { posts: &["hush", "ptt_start"], drop_followup: true, ..none },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_phase_follows_what_is_drawn() {
        assert_eq!(phase(false, true, 3), Phase::NoCard);
        assert_eq!(phase(true, true, 0), Phase::FirstThinking);
        assert_eq!(phase(true, false, 0), Phase::Reply);
        assert_eq!(phase(true, true, 2), Phase::FollowUp);
    }

    #[test]
    fn a_follow_up_hold_never_posts_stop_and_a_cancelled_first_question_does() {
        assert_eq!(plan(Phase::FollowUp, true).posts, &["hush", "ptt_start"]);
        assert_eq!(plan(Phase::Reply, false).posts, &["hush", "ptt_start"]);
        assert_eq!(plan(Phase::FirstThinking, false).posts, &["stop", "ptt_start"]);
        assert_eq!(plan(Phase::NoCard, false).posts, &["ptt_start"]);
    }

    #[test]
    fn a_hold_waits_a_quarter_of_a_second_then_shades_the_bar_across_and_opens_at_eight_tenths() {
        use super::super::corner_menu::{BarHold, CornerMenu, HOLD_MS, HOLD_SLOP, HOLD_WAIT_MS};
        assert_eq!((HOLD_WAIT_MS, HOLD_MS, HOLD_WAIT_MS + HOLD_MS, HOLD_SLOP), (250.0, 550.0, 800.0, 4.0));
        let (mut h, at) = (BarHold::default(), (50.0, 60.0));
        assert!(!h.active(0.0) && !h.step(0.0, at, true), "nothing is held at rest");
        h.press(1000.0, at);
        assert_eq!((h.shade(1000.0), h.shade(1150.0), h.shade(1250.0)), (0.0, 0.0, 0.0), "a plain click, even one a quarter second long, draws nothing");
        assert_eq!((h.shade(1525.0), h.shade(1800.0)), (0.5, 1.0));
        assert_eq!((h.leg(1040.0), h.leg(1525.0)), (Some((1.0, 210.0, 550.0, 1000.0)), Some((1.0, 0.0, 275.0, 1000.0))), "one stretch, handed over at the press");
        assert!(!h.step(1799.0, at, true) && h.active(1799.0), "not yet across");
        assert!(h.step(1800.0, (53.0, 60.0), true), "across: the menu opens, and a 3 pt shake is still a hold");
        assert!(!h.step(1816.0, at, true) && !h.active(1816.0) && h.shade(1816.0) == 0.0, "it opens once and the shade is gone");
        // Let go at the halfway point: the shade runs back from there and nothing opens.
        h.press(2000.0, at);
        assert!(!h.step(2525.0, at, false));
        assert_eq!((h.shade(2525.0), h.shade(2615.0), h.shade(2705.0)), (0.5, 0.25, 0.0));
        assert_eq!((h.leg(2615.0), h.leg(2705.0)), (Some((0.0, 0.0, 90.0, 2525.0)), None), "one stretch back");
        assert!(h.active(2615.0) && !h.active(2705.0), "redraws stop when the shade is back");
        assert!(!h.step(3000.0, at, true), "holding again without a new press opens nothing");
        // A pointer that moves 5 pt, as when text is picked, ends the hold; so does closing the column.
        h.press(4000.0, at);
        assert!(!h.step(4300.0, (55.0, 60.0), true) && !h.step(5000.0, (55.0, 60.0), true));
        let mut m = CornerMenu::default();
        m.hold.press(0.0, at);
        m.reset();
        assert!(!m.hold.active(10.0) && !m.hold.step(900.0, at, true));
    }
}
