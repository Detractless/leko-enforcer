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
}
