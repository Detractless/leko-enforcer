//! The footer a reply card carries, and the three lines the pill sends back. A missing footer is
//! no footer; a broken one (not an object, too many options, an unknown mode, a label over 80
//! characters) is refused whole with one reason, so the card still shows and nothing crashes.

use serde_json::{json, Value};

pub const MAX_OPTIONS: usize = 512;
pub const MAX_LABEL_CHARS: usize = 80;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode { Select, Say, Type, Upload }

#[derive(Clone, Debug, PartialEq)]
pub struct Choice { pub id: String, pub label: String, pub mode: Mode, /// Drawn as a filled chip.
    pub primary: bool }

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Footer {
    pub node: String,
    pub options: Vec<Choice>,
    /// Seconds left before the question expires; None when the sender gave none (never expires).
    pub ttl_s: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub enum Parsed { Absent, Shown(Footer), Broken(String) }

/// Reads the `footer` of a `reply_card` message.
pub fn parse(event: &Value) -> Parsed {
    let Some(raw) = event.get("footer").filter(|f| !f.is_null()) else { return Parsed::Absent };
    // The empty footer `{node: null, options: []}` is how voice clears the buttons: no footer, no log.
    let no_node = raw.get("node").map_or(true, Value::is_null);
    if no_node && raw.get("options").and_then(Value::as_array).is_some_and(Vec::is_empty) { return Parsed::Absent; }
    match read(raw) {
        Ok(footer) if footer.options.is_empty() => Parsed::Absent,
        Ok(footer) => Parsed::Shown(footer),
        Err(why) => Parsed::Broken(why),
    }
}

fn read(raw: &Value) -> Result<Footer, String> {
    let node = raw.get("node").and_then(Value::as_str).filter(|n| !n.is_empty()).ok_or("no node")?;
    let list = raw.get("options").and_then(Value::as_array).ok_or("options is not a list")?;
    if list.len() > MAX_OPTIONS { return Err(format!("{} options, at most {MAX_OPTIONS}", list.len())); }
    let mut options = Vec::with_capacity(list.len());
    for item in list {
        let text = |key: &str| item.get(key).and_then(Value::as_str).filter(|t| !t.is_empty());
        let (id, label) = (text("id").ok_or("an option has no id")?, text("label").ok_or("an option has no label")?);
        if label.chars().count() > MAX_LABEL_CHARS { return Err(format!("a label is over {MAX_LABEL_CHARS} characters")); }
        let mode = match text("mode").unwrap_or("select") {
            "select" => Mode::Select,
            "say" => Mode::Say,
            "type" => Mode::Type,
            "upload" => Mode::Upload,
            other => return Err(format!("unknown mode {other}")),
        };
        let primary = item.get("primary").and_then(Value::as_bool).unwrap_or(false);
        options.push(Choice { id: id.to_string(), label: label.to_string(), mode, primary });
    }
    let ttl_s = raw.get("ttl_s").and_then(Value::as_f64).filter(|t| t.is_finite() && *t >= 0.0);
    Ok(Footer { node: node.to_string(), options, ttl_s })
}

/// A footer plus whether its one answer has gone out, and when its buttons run out (ms on the
/// pill's clock, set by `arm`). A new reply makes a new question.
#[derive(Clone, Debug, Default)]
pub struct Question { pub footer: Footer, sent: bool, deadline: Option<f64> }

impl Question {
    pub fn new(footer: Footer) -> Self { Question { footer, sent: false, deadline: None } }

    /// Starts the question's clock at `now` ms: the buttons run out `ttl_s` seconds later.
    pub fn arm(&mut self, now: f64) { self.deadline = self.footer.ttl_s.map(|s| now + s * 1000.0); }

    /// When the buttons run out, in ms; None when the question never expires.
    pub fn deadline(&self) -> Option<f64> { self.deadline }

    fn once(&mut self, line: Value) -> Option<String> {
        if self.sent { return None; }
        self.sent = true;
        Some(line.to_string())
    }

    /// The `footer_pick` line for option `i`. Only the first answer of a question goes out.
    pub fn pick(&mut self, i: usize) -> Option<String> {
        let id = self.footer.options.get(i)?.id.clone();
        self.once(json!({"action": "footer_pick", "node": self.footer.node, "id": id}))
    }

    /// The `footer_text` line for option `i`. Empty text sends nothing.
    pub fn text(&mut self, i: usize, text: &str) -> Option<String> {
        let (id, text) = (self.footer.options.get(i)?.id.clone(), text.trim());
        if text.is_empty() { return None; }
        self.once(json!({"action": "footer_text", "node": self.footer.node, "id": id, "text": text}))
    }

    /// The `footer_file` line for option `i`.
    pub fn file(&mut self, i: usize, path: &str) -> Option<String> {
        let id = self.footer.options.get(i)?.id.clone();
        self.once(json!({"action": "footer_file", "node": self.footer.node, "id": id, "path": path}))
    }

    pub fn sent(&self) -> bool { self.sent }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(options: Value) -> Value { json!({"footer": {"node": "ask_target_kind", "options": options}}) }

    fn website() -> Footer {
        match parse(&card(json!([{"id": "website", "label": "A website", "mode": "select"}, {"id": "app", "label": "An app", "mode": "select"}]))) {
            Parsed::Shown(f) => f,
            other => panic!("{other:?}"),
        }
    }

    /// AC-013: "a footer with 84 options is shown and one with 513 is refused"
    #[test]
    fn a_footer_with_84_options_is_shown_and_one_with_513_is_refused() {
        let make = |n: usize| -> Value { json!((0..n).map(|i| json!({"id": format!("o{i}"), "label": "x", "mode": "select"})).collect::<Vec<_>>()) };
        match parse(&card(make(84))) {
            Parsed::Shown(f) => assert_eq!(f.options.len(), 84),
            other => panic!("{other:?}"),
        }
        assert!(matches!(parse(&card(make(512))), Parsed::Shown(_)));
        match parse(&card(make(513))) {
            Parsed::Broken(why) => assert!(why.contains("513 options"), "{why}"),
            other => panic!("{other:?}"),
        }
        println!("a footer with 84 options is shown and one with 513 is refused: ok");
    }

    /// AC-008: "a footer's buttons disappear when its time runs out"
    #[test]
    fn a_footers_buttons_disappear_when_its_time_runs_out() {
        use crate::native::controller::Controller;
        let event = json!({"type": "reply_card", "text": "Which kind?", "footer": {"node": "ask_target_kind", "ttl_s": 20,
            "options": [{"id": "app", "label": "Apps"}, {"id": "website", "label": "Websites"}]}});
        let Parsed::Shown(f) = parse(&event) else { panic!("shown") };
        assert_eq!(f.ttl_s, Some(20.0));
        let mut q = Question::new(f);
        assert_eq!(q.deadline(), None, "no clock before it is armed");
        q.arm(1000.0);
        assert_eq!(q.deadline(), Some(21_000.0));
        let mut c = Controller::new(false);
        c.handle_message(&event, 1000.0);
        assert_eq!(c.footer.count(), 2, "the buttons show");
        assert_eq!(c.footer.deadline(), Some(21_000.0));
        c.advance(20_999.0);
        assert_eq!(c.footer.count(), 2, "one millisecond early they stay");
        c.advance(21_000.0);
        assert_eq!(c.footer.count(), 0, "at the deadline they are gone");
        assert_eq!(c.footer.deadline(), None);
        // A footer with no ttl_s never expires.
        let mut c = Controller::new(false);
        c.handle_message(&json!({"type": "reply_card", "text": "Hi", "footer": {"node": "n", "options": [{"id": "a", "label": "A"}]}}), 1000.0);
        assert_eq!(c.footer.deadline(), None);
        println!("a footer's buttons disappear when its time runs out: ok");
    }

    /// AC-013: "an empty footer clears quietly"
    #[test]
    fn an_empty_footer_clears_quietly() {
        assert_eq!(parse(&json!({"footer": {"node": null, "options": []}})), Parsed::Absent);
        assert_eq!(parse(&json!({"footer": {"options": []}})), Parsed::Absent);
        assert_eq!(parse(&json!({"footer": {"node": "n", "options": []}})), Parsed::Absent);
        assert_eq!(parse(&json!({"footer": {"options": [{"id": "a", "label": "A"}]}})), Parsed::Broken("no node".into()));
        let mut state = crate::native::footer::mode::FooterState::default();
        state.on_reply(&card(json!([{"id": "a", "label": "A"}])));
        state.on_reply(&json!({"footer": {"node": null, "options": []}}));
        assert_eq!(state.count(), 0, "the empty footer cleared the buttons");
        println!("an empty footer clears quietly: ok");
    }

    /// AC-005: "a pick is sent once per question"
    #[test]
    fn a_pick_is_sent_once_per_question() {
        let mut q = Question::new(website());
        let line = q.pick(0).expect("the first click goes out");
        assert_eq!(line, r#"{"action":"footer_pick","node":"ask_target_kind","id":"website"}"#);
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v, json!({"action": "footer_pick", "node": "ask_target_kind", "id": "website"}));
        assert_eq!(q.pick(1), None, "later clicks send nothing");
        assert_eq!(q.pick(0), None);
        assert_eq!(q.text(0, "x"), None);
        assert!(q.sent());
        // A new reply is a new question and may answer again.
        assert!(Question::new(website()).pick(1).is_some());
        // An index past the end sends nothing and does not use up the answer.
        let mut q = Question::new(website());
        assert_eq!(q.pick(9), None);
        assert!(q.pick(0).is_some());
        // Text and file lines carry their fields; empty text sends nothing.
        let mut q = Question::new(website());
        assert_eq!(q.text(0, "   "), None);
        let v: Value = serde_json::from_str(&q.text(0, " reddit.com ").unwrap()).unwrap();
        assert_eq!(v, json!({"action": "footer_text", "node": "ask_target_kind", "id": "website", "text": "reddit.com"}));
        let v: Value = serde_json::from_str(&Question::new(website()).file(1, "/tmp/a.txt").unwrap()).unwrap();
        assert_eq!(v, json!({"action": "footer_file", "node": "ask_target_kind", "id": "app", "path": "/tmp/a.txt"}));
        println!("a pick is sent once per question: ok");
    }

    /// AC-017: "a broken footer payload shows the card without a footer"
    #[test]
    fn a_broken_footer_payload_shows_the_card_without_a_footer() {
        let many: Vec<Value> = (0..513).map(|i| json!({"id": format!("o{i}"), "label": "x", "mode": "select"})).collect();
        let long = "y".repeat(81);
        let broken = [
            card(json!(many)),
            card(json!([{"id": "a", "label": "A", "mode": "dance"}])),
            card(json!([{"id": "a", "label": long, "mode": "select"}])),
            card(json!([{"label": "A"}])),
            card(json!("not a list")),
            json!({"footer": {"options": [{"id": "a", "label": "A"}]}}),
            json!({"footer": 7}),
            json!({"footer": [1, 2]}),
        ];
        for event in &broken {
            assert!(matches!(parse(event), Parsed::Broken(_)), "{event}");
        }
        // Missing, null and empty are simply no footer; twelve options and an 80 character label are fine.
        assert_eq!(parse(&json!({"text": "hi"})), Parsed::Absent);
        assert_eq!(parse(&json!({"footer": null})), Parsed::Absent);
        assert_eq!(parse(&card(json!([]))), Parsed::Absent);
        let twelve: Vec<Value> = (0..12).map(|i| json!({"id": format!("o{i}"), "label": "y".repeat(80), "mode": "say"})).collect();
        assert!(matches!(parse(&card(json!(twelve))), Parsed::Shown(f) if f.options.len() == 12 && f.options[0].mode == Mode::Say));
        // The mode defaults to select, and type and upload are read.
        let modes = card(json!([{"id": "a", "label": "A"}, {"id": "t", "label": "Type", "mode": "type"}, {"id": "u", "label": "Up", "mode": "upload"}]));
        let Parsed::Shown(f) = parse(&modes) else { panic!("modes") };
        assert_eq!(f.options.iter().map(|o| o.mode).collect::<Vec<_>>(), vec![Mode::Select, Mode::Type, Mode::Upload]);
        println!("a broken footer payload shows the card without a footer: ok");
    }
}
