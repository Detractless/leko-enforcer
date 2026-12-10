//! The last turns of the open pill thread, kept in memory and shown to the router as state.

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

    /// The GLiDE state for `text`. Empty history gives `text` itself, so the first turn of a
    /// thread is routed byte for byte as `route_turn` does.
    pub fn state_for(&self, text: &str) -> String {
        if self.turns.is_empty() {
            return text.to_string();
        }
        let mut state = String::from("Earlier in this conversation:\n");
        for turn in &self.turns {
            state.push_str(&format!("User: {}\n", turn.user));
            if !turn.maeve.is_empty() {
                state.push_str(&format!("Maeve: {}\n", turn.maeve));
            }
        }
        state.push_str(&format!("\nLatest user message: {text}"));
        state
    }
}
