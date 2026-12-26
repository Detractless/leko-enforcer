//! Sends a finished form to `leko-model-ask add` and takes the answer back. The program runs off
//! the main thread with the form's words on its input only (never on its command line, never in a
//! file), and the bar's copy of those words is wiped as soon as they are written. The answer is one
//! line of JSON; the controller reads it at its next redraw. The bar holds no key store and no
//! service address: this program is the only thing that touches either.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use super::form_fields::Way;
use super::form_state::{Phase, Step};
use crate::native::controller::Controller;
use crate::native::model_strip::strip_lists::Page;
use crate::native::thread::corner_menu::Hot;

const KEY_ESC: u16 = 53;

/// What the program said: done, or why not and up to three close names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer { pub ok: bool, pub why: String, pub close: Vec<String>, pub id: String, pub found: Option<serde_json::Value> }

/// The answers that came, each with the number of its run.
static ANSWERS: Mutex<Vec<(u64, Answer)>> = Mutex::new(Vec::new());
static NEXT_RUN: AtomicU64 = AtomicU64::new(1);
// One per test thread: a stand-in is never seen by another test that runs at the same time.
#[cfg(test)]
thread_local! { static OVERRIDE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) }; }
/// Tests that point the app at a stand-in helper take this first, so no two share it.
#[cfg(test)]
pub(crate) static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Makes the next sends start `path` instead of the real program (tests only); none gives it back.
#[cfg(test)]
pub fn use_helper(path: Option<PathBuf>) { OVERRIDE.with(|o| *o.borrow_mut() = path); }

/// The program beside this one. Only a debug run (`LEKO_PILL_DEBUG=1`) may point `LEKO_MODEL_ASK` at another.
pub fn helper_path() -> PathBuf {
    #[cfg(test)]
    if let Some(path) = OVERRIDE.with(|o| o.borrow().clone()) { return path; }
    if std::env::var("LEKO_PILL_DEBUG").is_ok_and(|v| v == "1") {
        if let Some(path) = std::env::var_os("LEKO_MODEL_ASK") { return path.into(); }
    }
    std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join("leko-model-ask"))).unwrap_or_else(|| PathBuf::from("leko-model-ask"))
}

/// The text on the clipboard, or nothing.
pub fn clipboard() -> String {
    Command::new("/usr/bin/pbpaste").stdin(Stdio::null()).stderr(Stdio::null()).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}

fn failed() -> Answer { Answer { ok: false, why: "not_started".to_string(), close: Vec::new(), id: String::new(), found: None } }

/// Runs the program with `payload` on its input and reads its one line of JSON. A look-up
/// payload runs the `look` word on the name instead: nothing is written, nothing on its input.
fn run(program: &Path, payload: String) -> Answer {
    let mut command = Command::new(program);
    let name = super::local_forms::looked_name(&payload);
    match &name {
        Some(name) => command.arg("look").arg(name),
        None => command.arg("add"),
    };
    let spawned = command.stdin(if name.is_some() { Stdio::null() } else { Stdio::piped() }).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut child) = spawned else { return failed() };
    if let Some(mut input) = child.stdin.take() {
        let mut bytes = payload.into_bytes();
        let wrote = input.write_all(&bytes);
        bytes.fill(0);
        drop(input);
        if wrote.is_err() { let _ = child.wait(); return failed(); }
    }
    let Ok(out) = child.wait_with_output() else { return failed() };
    let text = String::from_utf8_lossy(&out.stdout);
    let Some(value) = text.lines().rev().find(|l| !l.trim().is_empty()).and_then(|l| serde_json::from_str::<serde_json::Value>(l).ok()) else { return failed() };
    let close = value["close"].as_array().map(|a| a.iter().filter_map(|n| n.as_str().map(str::to_string)).take(3).collect()).unwrap_or_default();
    let ok = value["ok"].as_bool() == Some(true) && out.status.success();
    let found = (ok && value.get("revision").is_some()).then(|| value.clone());
    Answer { ok, why: value["why"].as_str().unwrap_or("service_error").to_string(), close, id: value["id"].as_str().unwrap_or_default().to_string(), found }
}

/// Starts the program off the main thread and gives the number of the run; the answer waits under
/// that number for `Controller::form_poll`.
pub fn start(payload: String) -> u64 {
    let (program, number) = (helper_path(), NEXT_RUN.fetch_add(1, Ordering::Relaxed));
    std::thread::spawn(move || {
        let answer = run(&program, payload);
        ANSWERS.lock().unwrap_or_else(|p| p.into_inner()).push((number, answer));
    });
    number
}

/// The answer of run `number`, once.
fn take(number: u64) -> Option<Answer> {
    let mut all = ANSWERS.lock().unwrap_or_else(|p| p.into_inner());
    let at = all.iter().position(|(n, _)| *n == number)?;
    Some(all.remove(at).1)
}

impl Controller {
    /// A key while the page shows: the open form takes it, any other page goes on as before.
    /// `None` (Esc) lets the key step the page back.
    pub fn page_key_text(&mut self, code: u16, letter: Option<char>, shift: bool, now: f64) -> Option<bool> {
        if !self.thread.menu.lists.settings() { return None; }
        let in_form = self.thread.menu.lists.page == Page::Form && self.thread.menu.lists.form.is_some();
        if self.thread.menu.lists.page == Page::Browse { return self.browse_key(code, letter, now); }
        if !in_form { return self.page_key(code, now); }
        if code == KEY_ESC { return None; }
        // The real text box in the lit row takes its own keys; Tab, Return and the arrows are still the form's.
        if self.thread.menu.lists.form.as_ref().is_some_and(|f| super::field_box::left_to_box(f, code)) { return Some(false); }
        let step = self.thread.menu.lists.form.as_mut().map_or(Step::Stay, |f| f.key(code, letter, shift));
        self.form_step(step);
        Some(true)
    }

    /// Pasted text goes into the open form's lit row; false when no form is open.
    pub fn form_paste(&mut self, text: &str) -> bool {
        if self.browse_paste(text, crate::native::now_ms()) { return true; }
        let lists = &mut self.thread.menu.lists;
        // With the box in the lit row the box pastes by itself.
        let Some(form) = lists.form.as_mut().filter(|f| !f.boxed && lists.page == Page::Form && lists.open == crate::native::model_strip::strip_lists::Open::Menu) else { return false };
        form.paste(text);
        true
    }

    /// A tap on row `i` of the open form.
    pub fn form_tap(&mut self, i: usize) {
        let step = self.thread.menu.lists.form.as_mut().map_or(Step::Stay, |f| f.tap(i));
        self.form_step(step);
    }

    fn form_step(&mut self, step: Step) {
        let lit = self.thread.menu.lists.form.as_ref().and_then(|f| f.lit());
        if let Some(focus) = lit { self.thread.menu.hot = Hot::Row(focus); }
        match step {
            Step::Stay => {}
            Step::Send(payload) => self.form_runs.push(start(payload)),
            Step::Pick => self.form_pick(),
            Step::Leave => { self.thread.menu.lists.back(); self.thread.menu.hot = Hot::None; }
        }
    }

    /// True while the program works on a sent form, so the app keeps redrawing.
    pub fn form_waiting(&self) -> bool { !self.form_runs.is_empty() || self.browse_waiting() }

    /// Takes each answer that came. Only the form sent last, still open and checking, shows its
    /// answer; a form that was left shows nothing, but a model it added is looked for all the same.
    pub fn form_poll(&mut self) {
        let last = self.form_runs.last().copied();
        for number in self.form_runs.clone() {
            let Some(answer) = take(number) else { continue };
            self.form_runs.retain(|n| *n != number);
            let open = self.thread.menu.lists.form.as_ref().is_some_and(|f| f.phase == Phase::Checking);
            if open && Some(number) == last { self.form_answer(answer); } else if answer.ok { self.post("check_models"); }
        }
    }

    /// A model added: the form goes, the Models page shows and the voice looks at its models again.
    /// Else the form says why not.
    fn form_answer(&mut self, answer: Answer) {
        let lists = &mut self.thread.menu.lists;
        if let (Some(form), Some(found)) = (lists.form.as_mut(), &answer.found) {
            // A look-up: the name and size wait for the user's confirm; nothing is saved yet.
            form.looked(found);
            return;
        }
        let hub = lists.form.as_ref().is_some_and(|f| f.way == Way::Hub);
        if let Some(form) = lists.form.as_mut() { form.reply(answer.ok, &answer.why, &answer.close); }
        if answer.ok {
            lists.form = None;
            lists.show_models_page();
            self.thread.menu.hot = Hot::None;
            self.post("check_models");
            if hub && !answer.id.is_empty() { self.post(&format!("get_model_{}", answer.id)); }
        } else if let Some(focus) = self.thread.menu.lists.form.as_ref().map(|f| f.focus) {
            self.thread.menu.hot = Hot::Row(focus);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::file_window;
    use crate::native::model_strip::model_states::ModelChoice;
    use crate::native::model_strip::strip_lists::Open;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;

    const SECRET: &str = "sk-SECRETSECRET-12345";
    /// A stand-in program that writes its input to `seen` and answers with `line`.
    fn stand_in(dir: &Path, line: &str) -> PathBuf {
        let (exe, seen) = (dir.join("helper.sh"), dir.join("seen"));
        std::fs::write(&exe, format!("#!/bin/sh\necho \"$*\" > '{d}/argv'\ncat > '{s}'\necho '{line}'\n", d = dir.display(), s = seen.display())).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        exe
    }

    fn form_page() -> Controller {
        let mut c = Controller::new(false);
        c.click_down(0.0);
        let list = json!([{"id": "instant", "name": "Instant", "group": "device", "state": "ready"}]);
        c.thread.menu.lists.follow(ModelChoice::from_value(&json!({"modelList": list})));
        c.menu_toggle();
        c.menu_row(2, 1.0);
        let last = c.thread.menu.lists.page_items() - 1;
        c.menu_row(last, 2.0);
        c.take_posts();
        c
    }

    fn type_text(c: &mut Controller, text: &str) { for ch in text.chars() { c.page_key_text(0, Some(ch), false, 5.0); } }

    fn wait_for_answer(c: &mut Controller) {
        for _ in 0..200 {
            c.form_poll();
            if !c.form_waiting() { return; }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        panic!("the stand-in program never answered");
    }

    #[test]
    fn a_key_goes_only_to_the_program_and_an_answer_ends_or_keeps_the_form() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let dir = std::env::temp_dir().join(format!("leko-form-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        for (line, ok) in [(r#"{"ok":false,"why":"key_refused","close":[]}"#, false), (r#"{"ok":true,"id":"own-x","name":"gpt","already":false}"#, true)] {
            use_helper(Some(stand_in(&dir, line)));
            let mut c = form_page();
            c.menu_row(0, 3.0);
            assert_eq!((c.thread.menu.lists.page, c.thread.menu.lists.page_title()), (Page::Form, "API key"));
            c.page_key_text(48, None, false, 5.0);
            type_text(&mut c, "gpt-4o");
            c.page_key_text(48, None, false, 6.0);
            type_text(&mut c, SECRET);
            assert!(!format!("{:?}", c.thread.menu.lists).contains("SECRET") && !c.thread.menu.lists.form.as_ref().unwrap().lines().join("").contains("SECRET"));
            assert_eq!(c.page_key_text(36, None, false, 7.0), Some(true));
            assert!(c.form_waiting());
            wait_for_answer(&mut c);
            let (seen, argv) = (std::fs::read_to_string(dir.join("seen")).unwrap(), std::fs::read_to_string(dir.join("argv")).unwrap());
            assert!(seen.contains(SECRET) && seen.contains("gpt-4o"), "the program's input holds the words");
            assert_eq!(argv.trim(), "add", "the key is never on the command line");
            assert!(!format!("{:?}", c.thread.menu.lists).contains("SECRET") && c.take_posts().iter().all(|p| !p.contains("SECRET")));
            if ok {
                assert_eq!((c.thread.menu.lists.page, c.thread.menu.lists.open), (Page::Models, Open::Menu));
                assert!(c.thread.menu.lists.form.is_none());
                assert_eq!(c.take_posts(), Vec::<String>::new(), "the posts were taken above");
            } else {
                let form = c.thread.menu.lists.form.as_ref().unwrap();
                assert_eq!(form.lines().last().map(String::as_str), Some("That key was refused"));
                assert_eq!(c.page_key_text(53, None, false, 8.0), None, "Esc steps back");
                c.escape(9.0);
                assert!(c.thread.menu.lists.form.is_none() && c.thread.menu.lists.page == Page::Add, "Esc drops the form");
            }
        }
        // A program that is not there gives the one general line.
        use_helper(Some(dir.join("missing")));
        let mut c = form_page();
        c.menu_row(1, 3.0);
        (c.page_key_text(48, None, false, 4.0), type_text(&mut c, "Mine")); // a tool form is at rest until Tab
        c.page_key_text(48, None, false, 5.0);
        type_text(&mut c, "/bin/ls");
        c.page_key_text(36, None, false, 6.0);
        wait_for_answer(&mut c);
        assert_eq!(c.thread.menu.lists.form.as_ref().unwrap().lines().last().map(String::as_str), Some("That model could not be added"));
        use_helper(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_refused_key_shows_its_plain_reason_and_keeps_what_was_typed() {
        use super::super::form_fields::Field;
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let dir = std::env::temp_dir().join(format!("leko-form-refused-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        use_helper(Some(stand_in(&dir, r#"{"ok":false,"why":"key_chars","close":[]}"#)));
        let mut c = form_page();
        c.menu_row(0, 3.0);
        for (code, text) in [(48, ""), (0, "gpt-4o"), (48, ""), (0, "sk-SECRET a\"b"), (36, "")] { if code != 0 { c.page_key_text(code, None, false, 5.0); } type_text(&mut c, text); }
        wait_for_answer(&mut c);
        let form = c.thread.menu.lists.form.as_ref().unwrap();
        assert_eq!((form.lines().last().map(String::as_str), form.focus, form.box_field()), (Some("A key has only plain letters, numbers and signs"), 2, Some(Field::Key)));
        assert_eq!((form.box_words(Field::Model), form.box_words(Field::Key)), ("gpt-4o".to_string(), "sk-SECRET a\"b".to_string()), "every typed row stays");
        assert!(form.lines().iter().all(|l| !l.contains("SECRET")) && !format!("{form:?}").contains("SECRET"), "the key is never repeated");
        use_helper(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_hugging_face_model_is_looked_up_then_added_only_after_the_confirm_and_a_file_is_added_in_place() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let dir = std::env::temp_dir().join(format!("leko-form-local-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        let seen = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
        let mut c = form_page();
        // The Hugging Face way now opens the Browse page, where a name or link is typed in its box.
        c.menu_row(2, 3.0);
        assert_eq!(c.thread.menu.lists.page, Page::Browse);
        assert!(c.thread.menu.lists.form.is_none());
        // A file: the window gives the path, the add words carry it, and no download starts.
        let mut c = form_page();
        c.menu_row(3, 3.0);
        file_window::use_choice(Some(Some("/data/a/model.gguf".to_string())));
        c.form_pick();
        assert!(c.thread.menu.lists.form.as_ref().unwrap().lines()[0].contains("/data/a/model.gguf"));
        use_helper(Some(stand_in(&dir, r#"{"ok":true,"id":"own-model","name":"model","already":false}"#)));
        c.menu_row(1, 5.0);
        wait_for_answer(&mut c);
        assert!(seen("seen").contains("\"kind\":\"file\"") && seen("seen").contains("/data/a/model.gguf"));
        assert_eq!(c.take_posts(), ["check_models"]);
        file_window::use_choice(None);
        use_helper(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_form_that_was_left_never_answers_in_the_next_one() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let dir = std::env::temp_dir().join(format!("leko-form-left-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        for (line, posts) in [(r#"{"ok":false,"why":"key_refused","close":[]}"#, 0), (r#"{"ok":true,"id":"own-x","name":"gpt","already":false}"#, 1)] {
            use_helper(Some(stand_in(&dir, line)));
            let mut c = form_page();
            c.menu_row(1, 3.0);
            (c.page_key_text(48, None, false, 4.0), type_text(&mut c, "Mine")); // a tool form is at rest until Tab
            c.page_key_text(48, None, false, 5.0);
            type_text(&mut c, "/bin/ls");
            c.page_key_text(36, None, false, 6.0);
            c.escape(7.0);
            assert!(c.thread.menu.lists.form.is_none() && c.form_waiting(), "left, and still working");
            c.menu_row(1, 8.0);
            (c.page_key_text(48, None, false, 8.5), type_text(&mut c, "Next"));
            let before = c.thread.menu.lists.form.as_ref().unwrap().lines();
            c.take_posts();
            wait_for_answer(&mut c);
            assert_eq!(c.thread.menu.lists.form.as_ref().map(|f| f.lines()), Some(before), "the open form is not touched");
            assert_eq!(c.take_posts().iter().filter(|p| p.contains("check_models")).count(), posts, "{line}");
        }
        use_helper(None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
