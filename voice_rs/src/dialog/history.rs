//! The last turns of the open pill thread, kept in memory for the pill and for Maeve's last
//! words in the frame summary. The turns themselves are never sent to the router.

use std::collections::VecDeque;

/// The pill's thread holds this many turns (`MAX_TURNS` in `ui/src/native/thread/turns.rs`).
pub const MAX_TURNS: usize = 12;
const LINE_CHARS: usize = 160;

/// One turn: what the user said and what Maeve answered (empty when she said nothing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryTurn {
    pub user: String,
    pub maeve: String,
}

/// At most `MAX_TURNS` turns, oldest first. It only grows by `push`, and only the owner of the
/// thread empties it, by dropping the whole context.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TurnHistory {
    turns: VecDeque<HistoryTurn>,
}

fn cut(text: &str) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    one_line.chars().take(LINE_CHARS).collect()
}

impl TurnHistory {
    pub fn is_empty(&self) -> bool {
        self.turns.is_empty()
    }

    pub fn len(&self) -> usize {
        self.turns.len()
    }

    pub fn turns(&self) -> impl Iterator<Item = &HistoryTurn> {
        self.turns.iter()
    }

    /// Adds a turn and drops the oldest ones beyond the cap.
    pub fn push(&mut self, user: &str, maeve: &str) {
        self.turns.push_back(HistoryTurn { user: cut(user), maeve: cut(maeve) });
        while self.turns.len() > MAX_TURNS {
            self.turns.pop_front();
        }
    }

    /// Replaces what the last turn shows the user said. A picked list is routed by a fixed phrase
    /// and shown by the names that were picked.
    pub fn show_last_user(&mut self, user: &str) {
        if let Some(turn) = self.turns.back_mut() {
            turn.user = cut(user);
        }
    }
}
