//! One add form: its fields, which row is lit, what each key does and the three states (fields,
//! checking, failed). Plain state with no drawing. The key is held only until the form is sent,
//! then wiped, and it shows only as dots: `Debug`, `lines` and every word posted leave it out.

use serde_json::json;

use super::form_fields::{self as ff, Field, Way, OTHER, SERVICES};
use super::form_lines::{self as words, fit, row_text};
use super::local_forms;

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
    /// Open the window that picks a model file.
    Pick,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Form {
    pub way: Way,
    pub focus: usize,
    pub phase: Phase,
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
        write!(f, "Form {{ way: {:?}, focus: {}, phase: {:?}, lines: {:?}, key: {} dots }}", self.way, self.focus, self.phase, self.lines(), self.key.chars().count())
    }
}

impl Form {
    pub fn new(way: Way) -> Form {
        Form { way, focus: 0, phase: Phase::Fields, service: 0, address: String::new(), model: String::new(), key: String::new(), name: String::new(), command: String::new(), link: String::new(), path: String::new(), pending: None }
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
            Field::Service | Field::File | Field::Send => None,
        }
    }

    fn text(&self, field: Field) -> &str {
        match field {
            Field::Address => &self.address,
            Field::Model => &self.model,
            Field::Name => &self.name,
            Field::Command => &self.command,
            Field::Link => &self.link,
            Field::File if self.path.is_empty() => ".gguf file",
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
            _ => row_text(*field, self.text(*field), self.key.chars().count(), i == self.focus && self.phase == Phase::Fields),
        }).collect()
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
            (self.focus, self.phase) = (at, Phase::Failed(words::FILL_IN.to_string()));
            return Step::Stay;
        }
        let payload = match self.way {
            Way::Hub => {
                let Some(repo) = local_forms::parse_repo(&self.link) else { return self.fail(words::reason_line("bad_name", &[])) };
                self.phase = Phase::Checking;
                return Step::Send(local_forms::look_words(&repo));
            }
            Way::File => {
                if self.path.is_empty() { return self.fail(words::reason_line("no_file", &[])); }
                self.phase = Phase::Checking;
                return Step::Send(local_forms::file_words(&self.path));
            }
            Way::Key => {
                let mut v = json!({"kind": "key", "service": SERVICES[self.service].0, "model": self.model.trim(), "key": self.key.trim()});
                if self.service == OTHER { v["address"] = json!(self.address.trim()); }
                v
            }
            Way::Tool => json!({"kind": "tool", "name": self.name.trim(), "command": self.command.trim()}),
        };
        ff::wipe(&mut self.key);
        self.phase = Phase::Checking;
        Step::Send(payload.to_string())
    }

    fn text_of(&self, field: Field) -> &str { if field == Field::Key { &self.key } else { self.text(field) } }

    fn fail(&mut self, line: String) -> Step {
        self.phase = Phase::Failed(line);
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

    /// The window gave the path of a model file (or was closed, with none).
    pub fn picked(&mut self, path: Option<String>) {
        if let Some(p) = path.filter(|p| !p.is_empty() && !p.chars().any(char::is_control)) { self.path = p; self.phase = Phase::Fields; }
    }

    /// A tap on row `i`: it lights the row; the service row steps to the next service, the file row
    /// asks for the window and the last row sends (or confirms a model that was looked up).
    pub fn tap(&mut self, i: usize) -> Step {
        if self.phase == Phase::Checking || i >= self.rows().len() { return Step::Stay; }
        if matches!(self.phase, Phase::Confirm(_)) && self.rows()[i] == Field::Send { self.focus = i; return self.confirm(); }
        self.clear_result();
        self.focus = i;
        match self.rows()[i] {
            Field::Service => { self.cycle_service(1); Step::Stay }
            Field::File => Step::Pick,
            Field::Send => self.submit(),
            _ => Step::Stay,
        }
    }

    /// A key: Tab and Shift-Tab (or Up and Down) move the lit row, Return goes on and sends from the
    /// last row, Left and Right change the service, Backspace and letters edit the lit row, Esc leaves.
    pub fn key(&mut self, code: u16, letter: Option<char>, shift: bool) -> Step {
        if code == ESC { return Step::Leave; }
        if self.phase == Phase::Checking { return Step::Stay; }
        let (rows, field) = (self.rows(), self.rows()[self.focus.min(self.rows().len() - 1)]);
        if matches!(self.phase, Phase::Confirm(_)) && matches!(code, RETURN | ENTER) { return self.confirm(); }
        self.clear_result();
        match code {
            RETURN | ENTER if field == Field::File => return Step::Pick,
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

    /// Pasted text goes into the lit row if it takes text.
    pub fn paste(&mut self, text: &str) {
        if self.phase == Phase::Checking { return; }
        self.clear_result();
        let field = self.rows()[self.focus.min(self.rows().len() - 1)];
        if let Some(t) = self.text_mut(field) { ff::push_all(field, t, text); }
    }

    /// The helper's answer: only a form that is checking takes it.
    pub fn reply(&mut self, ok: bool, why: &str, close: &[String]) {
        if self.phase != Phase::Checking { return; }
        if ok { self.phase = Phase::Done; return; }
        self.phase = Phase::Failed(words::reason_line(why, close));
        let want = match why { "bad_key" | "key_refused" | "no_key" => Field::Key, "no_model" => Field::Model, "tool_missing" => Field::Command, _ => Field::Send };
        self.focus = self.rows().iter().position(|f| *f == want).unwrap_or(self.rows().len() - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::strip_sizes::name_width;
    use crate::native::settings_pages::one_model::info_lines::narrow_room as line_room;

    fn type_in(form: &mut Form, text: &str) { for c in text.chars() { form.key(0, Some(c), false); } }

    #[test]
    fn a_form_is_filled_sent_and_left_by_keyboard_alone() {
        let mut f = Form::new(Way::Key);
        assert_eq!((f.rows(), f.phase.clone()), (vec![Field::Service, Field::Model, Field::Key, Field::Send], Phase::Fields));
        // Right steps the service, Other adds the address row, Left steps back.
        for _ in 0..4 { f.key(RIGHT, None, false); }
        assert_eq!(f.rows()[1], Field::Address);
        f.key(LEFT, None, false);
        assert_eq!(SERVICES[f.service].0, "openrouter");
        // Tab reaches the model row, letters go in, Backspace takes one out, Shift-Tab goes up.
        f.key(TAB, None, false);
        type_in(&mut f, "gpt-4o!");
        f.key(BACKSPACE, None, false);
        assert_eq!(f.model, "gpt-4o");
        f.key(TAB, None, true);
        assert_eq!(f.focus, 0);
        // Return on the model row goes on to the key row; an empty key is not sent, and its row is lit.
        f.key(DOWN, None, false);
        assert_eq!(f.key(RETURN, None, false), Step::Stay);
        assert_eq!(f.focus, 2);
        assert_eq!(f.key(RETURN, None, false), Step::Stay, "an empty key is not sent");
        assert_eq!((f.focus, f.lines().last().map(String::as_str)), (2, Some(words::FILL_IN)));
        f.paste("sk-test-123\n");
        let Step::Send(payload) = f.key(RETURN, None, false) else { panic!("Return on the last field sends") };
        let v: serde_json::Value = serde_json::from_str(&payload).unwrap();
        assert_eq!((v["kind"].as_str(), v["service"].as_str(), v["model"].as_str(), v["key"].as_str()), (Some("key"), Some("openrouter"), Some("gpt-4o"), Some("sk-test-123")));
        assert_eq!(f.phase, Phase::Checking);
        assert_eq!(f.lines().last().map(String::as_str), Some("Checking"));
        assert_eq!(f.key(TAB, None, false), Step::Stay, "keys wait while it checks");
        f.reply(false, "key_refused", &[]);
        assert_eq!((f.lines().last().map(String::as_str), f.rows()[f.focus]), (Some("That key was refused"), Field::Key));
        f.reply(true, "", &[]);
        assert!(matches!(f.phase, Phase::Failed(_)), "an answer after the first is ignored");
        assert_eq!(f.key(ESC, None, false), Step::Leave);
        // The tool form: name and command, then the Add row by tap.
        let mut t = Form::new(Way::Tool);
        type_in(&mut t, "My tool");
        t.key(TAB, None, false);
        type_in(&mut t, "/usr/bin/true");
        let Step::Send(payload) = t.tap(2) else { panic!("a tap on Add sends") };
        assert!(payload.contains("\"kind\":\"tool\"") && payload.contains("/usr/bin/true"));
        t.reply(true, "", &[]);
        assert_eq!(t.phase, Phase::Done);
    }

    #[test]
    fn every_form_state_and_error_line_fits_the_bar() {
        let codes = ["bad_request", "missing_field", "bad_field", "bad_key", "bad_address", "not_https", "bad_args", "key_refused", "no_model", "offline", "slow",
            "redirect", "too_big", "limit", "service_error", "list_broken", "list_save", "keychain", "tool_missing", "tool_not_run", "tool_failed", "empty", "unknown_model", "no_key", "kind_unsupported", "zzz"];
        let long = vec!["a-very-long-model-name-with-many-parts-1".repeat(2); 3];
        for way in [Way::Key, Way::Tool] {
            for service in 0..SERVICES.len() {
                let mut f = Form::new(way);
                f.service = service;
                for field in f.rows() { if let Some(t) = f.text_mut(field) { ff::push_all(field, t, &"w".repeat(100)); } }
                let mut states = vec![f.clone()];
                states.extend(codes.iter().map(|c| { let mut g = f.clone(); g.phase = Phase::Checking; g.reply(false, c, &long); g }));
                states.push(Form { phase: Phase::Done, ..f.clone() });
                states.push(Form { phase: Phase::Checking, ..f.clone() });
                for state in states {
                    for (i, line) in state.lines().iter().enumerate() {
                        assert!(!line.is_empty() && name_width(line) <= line_room(), "{way:?} {service} row {i}: {line:?}");
                    }
                }
            }
        }
        for code in codes { assert!(!words::reason_line(code, &[]).is_empty() && name_width(&words::reason_line(code, &[])) <= line_room(), "{code}"); }
    }

    #[test]
    fn each_typed_letter_changes_what_the_bar_compares_before_it_draws() {
        for way in [Way::Key, Way::Tool, Way::Hub] {
            let mut f = Form::new(way);
            if way == Way::Key { f.key(TAB, None, false); }
            for c in "ab".chars() { let before = format!("{f:?}"); type_in(&mut f, &c.to_string()); assert_ne!(format!("{f:?}"), before, "{way:?}"); }
        }
    }

    #[test]
    fn the_key_is_never_drawn_printed_or_posted() {
        const SECRET: &str = "sk-SECRETSECRET-12345";
        let mut f = Form::new(Way::Key);
        f.key(TAB, None, false);
        type_in(&mut f, "gpt-4o");
        f.key(TAB, None, false);
        type_in(&mut f, SECRET);
        let shown = f.lines().join("\n");
        assert!(!shown.contains(SECRET) && !shown.contains("SECRET") && shown.contains("Key: \u{2022}\u{2022}"), "dots only: {shown}");
        assert!(shown.matches('\u{2022}').count() == SECRET.len());
        assert!(!format!("{f:?}").contains("SECRET") && format!("{f:?}").contains("21 dots"), "{f:?}");
        let Step::Send(payload) = f.key(RETURN, None, false) else { panic!("sent") };
        assert!(payload.contains(SECRET), "the helper's input holds it");
        assert!(f.key.is_empty() && !format!("{f:?}").contains("SECRET") && !f.lines().join("").contains("SECRET"), "wiped once sent");
        assert_eq!(f.lines()[2], "Key: ");
    }
}
