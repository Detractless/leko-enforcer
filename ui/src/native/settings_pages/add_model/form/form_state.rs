//! One add form: its fields, which row is lit, what each key does and the three states (fields,
//! checking, failed). Plain state with no drawing. The key is held only until the form is sent,
//! then wiped, and it shows only as dots: `Debug`, `lines` and every word posted leave it out.

use serde_json::json;

use super::form_fields::{self as ff, Field, Way, OTHER, SERVICES};
use super::form_lines::{self as words, fit, row_text};
use super::{local_forms, path_words};

const TAB: u16 = 48;
const RETURN: u16 = 36;
const ENTER: u16 = 76;
const BACKSPACE: u16 = 51;
const ESC: u16 = 53;
const LEFT: u16 = 123;
const RIGHT: u16 = 124;
const DOWN: u16 = 125;
const UP: u16 = 126;

/// Where the form stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Fields,
    Checking,
    Failed(String),
    Done,
    /// A Hugging Face model was looked up: this line (name and size) waits for the user's confirm.
    Confirm(String),
}

/// What a key or a tap asks the page to do next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Stay,
    /// Start the helper with these words on its input.
    Send(String),
    /// Leave the form; what was typed is dropped.
    Leave,
    /// Open the window that picks a model file (Return in an empty File row).
    Pick,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Form {
    pub way: Way,
    pub focus: usize,
    pub phase: Phase,
    /// True while the app's real text box sits in the lit text row: that row paints only its name.
    pub boxed: bool,
    /// True while a form whose first row takes text waits for the user to pick a row: no row is lit,
    /// no box is open and letters or pastes are dropped. Any click, Tab, arrow or Return ends it.
    pub rest: bool,
    /// True after a chosen file filled the File row: the open box must take the new path.
    refill: bool,
    service: usize,
    address: String,
    model: String,
    key: String,
    name: String,
    command: String,
    link: String,
    path: String,
    /// The words for `add` of the model that waits for a confirm.
    pending: Option<String>,
}

impl std::fmt::Debug for Form {
    /// Never the key: only how many letters it has. The bar draws again only when this text changes
    /// (`StripLayers::render`), so it holds every drawn line.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Form {{ way: {:?}, focus: {}, rest: {}, boxed: {}, phase: {:?}, lines: {:?}, key: {} dots }}", self.way, self.focus, self.rest, self.boxed, self.phase, self.lines(), self.key.chars().count())
    }
}

impl Drop for Form {
    /// A form that is left takes its key's copy with it.
    fn drop(&mut self) { ff::wipe(&mut self.key); }
}

impl Form {
    pub fn new(way: Way) -> Form {
        let rest = ff::fields(way, 0)[0].is_text();
        Form { way, focus: 0, phase: Phase::Fields, boxed: false, rest, refill: false, service: 0, address: String::new(), model: String::new(), key: String::new(), name: String::new(), command: String::new(), link: String::new(), path: String::new(), pending: None }
    }

    /// The page's bold word.
    pub fn title(&self) -> &'static str {
        match self.way { Way::Key => "API key", Way::Tool => "Command-line tool", Way::Hub => "Hugging Face", Way::File => "File on this Mac" }
    }

    pub fn rows(&self) -> Vec<Field> { ff::fields(self.way, self.service) }

    fn text_mut(&mut self, field: Field) -> Option<&mut String> {
        match field {
            Field::Address => Some(&mut self.address),
            Field::Model => Some(&mut self.model),
            Field::Key => Some(&mut self.key),
            Field::Name => Some(&mut self.name),
            Field::Command => Some(&mut self.command),
            Field::Link => Some(&mut self.link),
            Field::File => Some(&mut self.path),
            Field::Service | Field::Send => None,
        }
    }

    fn text(&self, field: Field) -> &str {
        match field {
            Field::Address => &self.address,
            Field::Model => &self.model,
            Field::Name => &self.name,
            Field::Command => &self.command,
            Field::Link => &self.link,
            Field::File => &self.path,
            Field::Service => SERVICES[self.service].1,
            Field::Key | Field::Send => "",
        }
    }

    /// The text of each row, top to bottom, every one cut to fit the bar. The last row is the state.
    pub fn lines(&self) -> Vec<String> {
        self.rows().iter().enumerate().map(|(i, field)| match (field, &self.phase) {
            (Field::Send, Phase::Checking) => words::CHECKING.to_string(),
            (Field::Send, Phase::Failed(line)) => fit(line),
            (Field::Send, Phase::Done) => "Added".to_string(),
            (Field::Send, Phase::Confirm(line)) => fit(line),
            (Field::Send, Phase::Fields) => words::ADD.to_string(),
            _ if self.boxed && i == self.focus => field.title().to_string(),
            _ => row_text(*field, self.text(*field), self.key.chars().count()),
        }).collect()
    }

    /// The text row that has the cursor, when it takes a real box: not while a send is checked, and
    /// not while the form is at rest (no row is picked yet).
    pub fn box_field(&self) -> Option<Field> {
        self.rows().get(self.focus).copied().filter(|f| f.is_text() && self.phase != Phase::Checking && !self.rest)
    }

    /// The lit row, or none while the form is at rest.
    pub fn lit(&self) -> Option<usize> { (!self.rest).then_some(self.focus) }

    /// What each row needs to draw its hint: an empty text row gives its hint, except the row whose
    /// real box is open (the box shows its own).
    pub fn hints(&self) -> Vec<words::RowHint> {
        self.rows().iter().enumerate().map(|(i, f)| words::RowHint {
            title: f.title(), file: *f == Field::File,
            hint: if self.boxed && i == self.focus { "" } else { words::hint_for(*f, self.text_of(*f)) },
        }).collect()
    }

    /// True once after a chosen file filled the File row: the open box must be given the new words.
    pub fn take_refill(&mut self) -> bool { std::mem::take(&mut self.refill) }

    fn file_row(&self) -> usize { self.rows().iter().position(|f| *f == Field::File).unwrap_or(0) }

    /// The words the box of `field` starts with.
    pub fn box_words(&self, field: Field) -> String { self.text_of(field).to_string() }

    /// The box's words changed: the row keeps what its limit allows. Gives what the box must hold now.
    pub fn from_box(&mut self, field: Field, in_box: &str) -> String {
        let kept = super::field_box::reconcile(field, in_box);
        if self.phase != Phase::Checking && self.text_of(field) != kept {
            self.clear_result();
            if let Some(t) = self.text_mut(field) { *t = kept.clone(); }
        }
        kept
    }

    fn cycle_service(&mut self, step: isize) {
        self.service = (self.service as isize + step).rem_euclid(SERVICES.len() as isize) as usize;
        self.focus = self.focus.min(self.rows().len() - 1);
    }

    fn move_focus(&mut self, step: isize) {
        self.focus = (self.focus as isize + step).rem_euclid(self.rows().len() as isize) as usize;
    }

    /// Checks every needed row, wipes the key and gives the words for the helper.
    fn submit(&mut self) -> Step {
        let rows = self.rows();
        if let Some(at) = rows.iter().position(|f| f.is_text() && self.text_of(*f).trim().is_empty()) {
            (self.focus, self.phase, self.rest) = (at, Phase::Failed(words::FILL_IN.to_string()), false);
            return Step::Stay;
        }
        let payload = match self.way {
            Way::Hub => {
                let Some(repo) = local_forms::parse_repo(&self.link) else { return self.fail(words::reason_line("bad_name", &[])) };
                self.phase = Phase::Checking;
                return Step::Send(local_forms::look_words(&repo));
            }
            Way::File => {
                // The app only tidies the ends of the path; the helper alone judges the file.
                let Some(path) = path_words::tidy(&self.path, &path_words::home_folder()) else {
                    self.focus = self.file_row();
                    return self.fail(words::reason_line("bad_path", &[]));
                };
                self.phase = Phase::Checking;
                return Step::Send(local_forms::file_words(&path));
            }
            Way::Key => {
                let mut v = json!({"kind": "key", "service": SERVICES[self.service].0, "model": self.model.trim(), "key": self.key.trim()});
                if self.service == OTHER { v["address"] = json!(self.address.trim()); }
                v
            }
            Way::Tool => json!({"kind": "tool", "name": self.name.trim(), "command": self.command.trim()}),
        };
        // The key stays (as dots only) while the answer is awaited, so a refusal keeps every typed row.
        self.phase = Phase::Checking;
        Step::Send(payload.to_string())
    }

    /// True when every row is filled (the service row always is) and no answer is awaited: Add can be pressed.
    pub fn ready(&self) -> bool {
        self.phase != Phase::Checking && self.rows().iter().all(|f| match f {
            Field::Service | Field::Send => true,
            _ => !self.text_of(*f).trim().is_empty(),
        })
    }

    fn text_of(&self, field: Field) -> &str { if field == Field::Key { &self.key } else { self.text(field) } }

    fn fail(&mut self, line: String) -> Step {
        (self.phase, self.rest) = (Phase::Failed(line), false);
        Step::Stay
    }

    /// Any edit or tap clears an old result; a looked-up model no longer waits for its confirm.
    fn clear_result(&mut self) {
        if matches!(self.phase, Phase::Failed(_) | Phase::Done | Phase::Confirm(_)) { self.phase = Phase::Fields; self.pending = None; }
    }

    /// The user confirmed the looked-up model: only now are the words for `add` sent.
    fn confirm(&mut self) -> Step {
        let Some(words) = self.pending.take() else { return Step::Stay };
        self.phase = Phase::Checking;
        Step::Send(words)
    }

    /// The look-up answer: the model's name and size wait for a confirm; a broken answer is refused.
    pub fn looked(&mut self, found: &serde_json::Value) {
        if self.phase != Phase::Checking { return; }
        match local_forms::confirm_of(found) {
            Some((line, words)) => { (self.phase, self.pending) = (Phase::Confirm(line), Some(words)); self.focus = self.rows().len() - 1; }
            None => self.phase = Phase::Failed(words::reason_line("bad_answer", &[])),
        }
    }

    /// The window gave the path of a model file (or was closed, with none: nothing changes). The
    /// path takes the place of what was typed, and the cursor goes to the File row.
    pub fn picked(&mut self, path: Option<String>) {
        let Some(p) = path.filter(|p| !p.is_empty() && p.chars().count() <= Field::File.limit() && !p.chars().any(char::is_control)) else { return };
        if self.phase == Phase::Checking { return; }
        (self.path, self.phase, self.rest, self.refill) = (p, Phase::Fields, false, true);
        self.focus = self.file_row();
    }

    /// A tap on row `i`: it lights the row (a text row gets the cursor); the service row steps to the
    /// next service and the last row sends (or confirms a model that was looked up).
    pub fn tap(&mut self, i: usize) -> Step {
        if self.phase == Phase::Checking || i >= self.rows().len() { return Step::Stay; }
        if matches!(self.phase, Phase::Confirm(_)) && self.rows()[i] == Field::Send { (self.focus, self.rest) = (i, false); return self.confirm(); }
        self.clear_result();
        (self.focus, self.rest) = (i, false);
        match self.rows()[i] {
            Field::Service => { self.cycle_service(1); Step::Stay }
            Field::Send => self.submit(),
            _ => Step::Stay,
        }
    }

    /// A key: Tab and Shift-Tab (or Up and Down) move the lit row, Return goes on and sends from the
    /// last row, Left and Right change the service, Backspace and letters edit the lit row, Esc leaves.
    pub fn key(&mut self, code: u16, letter: Option<char>, shift: bool) -> Step {
        if code == ESC { return Step::Leave; }
        if self.phase == Phase::Checking { return Step::Stay; }
        if self.rest { return self.wake(code, shift); }
        let (rows, field) = (self.rows(), self.rows()[self.focus.min(self.rows().len() - 1)]);
        if matches!(self.phase, Phase::Confirm(_)) && matches!(code, RETURN | ENTER) { return self.confirm(); }
        self.clear_result();
        match code {
            RETURN | ENTER if field == Field::File && self.path.trim().is_empty() => return Step::Pick,
            TAB => self.move_focus(if shift { -1 } else { 1 }),
            DOWN => self.move_focus(1),
            UP => self.move_focus(-1),
            RETURN | ENTER if field == Field::Send || self.focus + 2 == rows.len() && field != Field::Service => return self.submit(),
            RETURN | ENTER => self.move_focus(1),
            LEFT | RIGHT if field == Field::Service => self.cycle_service(if code == RIGHT { 1 } else { -1 }),
            BACKSPACE => { if let Some(t) = self.text_mut(field) { t.pop(); } }
            _ => { if let (Some(c), Some(t)) = (letter, self.text_mut(field)) { ff::push(field, t, c); } }
        }
        Step::Stay
    }

    /// The first key of a form at rest: Tab, Down or Return puts the cursor in the first row, Up or
    /// Shift-Tab lights "Add". Every other key (letters, Backspace, Left, Right) changes nothing.
    fn wake(&mut self, code: u16, shift: bool) -> Step {
        match code {
            UP | TAB if code == UP || shift => (self.rest, self.focus) = (false, self.rows().len() - 1),
            TAB | DOWN | RETURN | ENTER => (self.rest, self.focus) = (false, 0),
            _ => {}
        }
        Step::Stay
    }

    /// Pasted text goes into the lit row if it takes text; a form at rest drops it.
    pub fn paste(&mut self, text: &str) {
        if self.phase == Phase::Checking || self.rest { return; }
        self.clear_result();
        let field = self.rows()[self.focus.min(self.rows().len() - 1)];
        if let Some(t) = self.text_mut(field) { ff::push_all(field, t, text); }
    }

    /// The helper's answer: only a form that is checking takes it.
    pub fn reply(&mut self, ok: bool, why: &str, close: &[String]) {
        if self.phase != Phase::Checking { return; }
        if ok { ff::wipe(&mut self.key); self.phase = Phase::Done; return; }
        self.phase = Phase::Failed(words::reason_line(why, close));
        let want = match why { "bad_key" | "key_refused" | "no_key" | "key_chars" | "keychain" => Field::Key, "no_model" => Field::Model, "tool_missing" => Field::Command,
            "file_gone" | "not_a_file" | "bad_file" | "no_file" | "no_memory" if self.way == Way::File => Field::File, _ => Field::Send };
        self.focus = self.rows().iter().position(|f| *f == want).unwrap_or(self.rows().len() - 1);
    }
}

#[cfg(test)]
#[path = "typing_fields/form_state_tests.rs"]
mod tests;
