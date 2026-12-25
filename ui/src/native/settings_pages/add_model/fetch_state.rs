//! What the bar knows of each download: the percent while it runs and one short hint after it
//! failed. It hangs on the settings state, so it stays when the pages shut and a new read of the
//! settings file carries it over. Plain data with no drawing.

use serde_json::Value;

use crate::native::model_strip::model_states::{Entry, ModelChoice, State, Via};
use crate::native::settings_pages::model_rows::{entry_of, mark_of, Mark};
use crate::native::settings_pages::page_rows::Action;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fetches {
    rings: Vec<(String, u8)>,
    hints: Vec<(String, &'static str)>,
}

impl Fetches {
    /// The latest percent of a running download.
    pub fn percent(&self, id: &str) -> Option<u8> { self.rings.iter().find(|r| r.0 == id).map(|r| r.1) }

    /// The one hint of a download that failed.
    pub fn hint(&self, id: &str) -> Option<&'static str> { self.hints.iter().find(|h| h.0 == id).map(|h| h.1) }

    fn set_ring(&mut self, id: &str, percent: u8) {
        match self.rings.iter_mut().find(|r| r.0 == id) {
            Some(r) => r.1 = percent,
            None => self.rings.push((id.to_string(), percent)),
        }
    }

    /// A download starts: the ring is at 0 and the old hint goes.
    pub fn start(&mut self, id: &str) { self.hints.retain(|h| h.0 != id); self.set_ring(id, 0); }

    /// A download ends or is stopped: the ring goes.
    pub fn stop(&mut self, id: &str) { self.rings.retain(|r| r.0 != id); }

    /// The pages shut: every hint goes.
    pub fn clear_hints(&mut self) { self.hints.clear(); }
}

/// The hint for the last status of a download; none for one that was stopped or finished.
pub fn hint_of(status: &str) -> Option<&'static str> {
    match status { "no_space" => Some("No space"), "offline" => Some("Offline"), "failed" => Some("Failed"), "unavailable" => Some("Unavailable"), _ => None }
}

/// The words beside a row's mark: the percent next to a ring, the hint of a failed download, or
/// the size on a row of the Add model page. Empty when the row has none.
pub fn side_text(choice: &ModelChoice, action: Action) -> String {
    if let Action::AddEntry(i) = action { return choice.add_models.get(i).map(|a| a.size.clone()).unwrap_or_default(); }
    let Some(entry) = entry_of(choice, action) else { return String::new() };
    match mark_of(choice, &entry) {
        Mark::Ring(p) => format!("{p}%"),
        Mark::Download => choice.fetch.hint(&entry.id).unwrap_or_default().to_string(),
        _ => String::new(),
    }
}

impl ModelChoice {
    fn set_state(&mut self, id: &str, state: State) {
        let mut list = self.entries();
        if let Some(e) = list.iter_mut().find(|e| e.id == id) { e.state = state; }
        self.list = Some(list);
    }

    /// A download starts here: the model has a row in the Loading state with its ring at 0. A
    /// model that had no row gets one after the last on-device row and leaves the add list.
    pub fn start_fetch(&mut self, id: &str, name: &str) {
        let mut list = self.entries();
        if !list.iter().any(|e| e.id == id) {
            let at = list.iter().rposition(|e| e.device).map_or(0, |i| i + 1);
            list.insert(at, Entry { id: id.to_string(), name: name.to_string(), device: true, state: State::Missing, via: Via::Nothing, about: Default::default() });
        }
        self.list = Some(list);
        self.add_models.retain(|a| a.id != id);
        self.set_state(id, State::Loading);
        self.fetch.start(id);
    }

    /// A download is stopped here: the row goes back to its download mark.
    pub fn stop_fetch(&mut self, id: &str) {
        self.fetch.stop(id);
        self.set_state(id, State::Missing);
    }

    /// A `model_progress` event: a percent moves the ring, a status ends the download. True when it was one.
    pub fn apply_progress(&mut self, event: &Value) -> bool {
        let Some(id) = event.get("id").and_then(Value::as_str) else { return false };
        if let Some(status) = event.get("status").and_then(Value::as_str) {
            self.fetch.stop(id);
            self.set_state(id, if status == "ready" { State::Ready } else { State::Missing });
            if let Some(hint) = hint_of(status) { self.fetch.hints.retain(|h| h.0 != id); self.fetch.hints.push((id.to_string(), hint)); }
        } else if let Some(p) = event.get("percent").and_then(Value::as_u64) {
            self.fetch.set_ring(id, p.min(100) as u8);
        }
        true
    }
}
