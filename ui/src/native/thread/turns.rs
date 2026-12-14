//! The earlier turns of one conversation. The newest turn lives in the card flow; every
//! turn that came before it is kept here, at most eleven, so the thread holds twelve.

use super::reply_thumbs::reply_ratings::Rated;
use super::settle_bubble::Settle;

pub const MAX_TURNS: usize = 12;
/// Characters of a user bubble that an earlier turn shows before the ellipsis.
pub const CUT_CHARS: usize = 105;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn {
    pub query: String,
    pub reply: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// The reply's id and thumb rating, carried along when the turn is archived.
    pub rated: Rated,
    /// The card's one-line summary, when the card it came from sent one.
    pub settle: Option<Settle>,
    /// The outcome icon (check, trash, plus or x) that starts the reply bubble.
    pub icon: Option<String>,
}

impl Turn {
    /// The reply as plain text: the words, then each table row with tabs between cells.
    pub fn plain_text(&self) -> String {
        let mut out = self.reply.trim_end().to_string();
        for row in &self.rows {
            if !out.is_empty() { out.push('\n'); }
            out.push_str(&row.join("\t"));
        }
        out
    }

    /// The words the thread draws for this turn: the settle summary, else the reply.
    pub fn shown(&self) -> &str { self.settle.as_ref().map_or(self.reply.as_str(), |s| s.text.as_str()) }

    /// The icon that starts its bubble: the settle's own, else the outcome's.
    pub fn icon(&self) -> Option<&str> { self.settle.as_ref().map(|s| s.icon.as_str()).or(self.icon.as_deref()) }

    pub fn has_reply(&self) -> bool { !self.reply.trim().is_empty() || !self.rows.is_empty() }
}

/// A query cut to its preview length with an ellipsis.
pub fn cut(query: &str) -> String {
    if query.chars().count() <= CUT_CHARS { return query.to_string(); }
    format!("{}…", query.chars().take(CUT_CHARS).collect::<String>())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turns { older: Vec<Turn> }

impl Turns {
    /// Keeps `turn` as the newest earlier turn; the oldest drops off at the cap.
    pub fn push(&mut self, turn: Turn) {
        self.older.push(turn);
        while self.older.len() > MAX_TURNS - 1 { self.older.remove(0); }
    }

    pub fn pop_last(&mut self) -> Option<Turn> { self.older.pop() }
    pub fn clear(&mut self) { self.older = Vec::new(); }
    pub fn len(&self) -> usize { self.older.len() }
    pub fn is_empty(&self) -> bool { self.older.is_empty() }
    pub fn last(&self) -> Option<&Turn> { self.older.last() }
    pub fn get_mut(&mut self, i: usize) -> Option<&mut Turn> { self.older.get_mut(i) }
    pub fn iter(&self) -> std::slice::Iter<'_, Turn> { self.older.iter() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(n: usize) -> Turn { Turn { query: format!("q{n}"), reply: format!("r{n}"), ..Default::default() } }

    #[test]
    fn the_thread_keeps_twelve_turns_with_the_newest_one() {
        let mut turns = Turns::default();
        for n in 0..20 { turns.push(turn(n)); }
        assert_eq!(turns.len(), MAX_TURNS - 1);
        assert_eq!(turns.iter().next().map(|t| t.query.as_str()), Some("q9"));
        assert_eq!(turns.last().map(|t| t.query.as_str()), Some("q19"));
    }

    #[test]
    fn plain_text_has_the_words_and_the_table_rows() {
        let t = Turn { reply: "Here you go. ".into(), rows: vec![vec!["a".into(), "b".into()]], ..Default::default() };
        assert_eq!(t.plain_text(), "Here you go.\na\tb");
        assert_eq!(cut(&"x".repeat(106)).chars().count(), CUT_CHARS + 1);
    }
}
