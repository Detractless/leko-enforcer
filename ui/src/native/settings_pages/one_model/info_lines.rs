//! The three quiet lines of a model's info page: its kind, its state and where a message goes.
//! Plain words with no drawing, so every model and state is checked in a fast test.

use super::super::model_rows::fit_name;
use crate::native::model_strip::model_states::{Entry, ModelChoice, State, Via};
use crate::native::model_strip::strip_lists::StripLists;
use crate::native::model_strip::strip_sizes::{name_width, BAR_W, BUTTON_PAD, ROWS_X};

/// How wide a line of the page may be: the rows' width less the padding on both sides.
pub fn line_room() -> f64 { BAR_W - 2.0 * ROWS_X - 2.0 * BUTTON_PAD }

const SENT_TO: &str = "Your message and your rules are sent to";

/// The kind, the state and the place of `entry`. A download in progress reads "Downloading"
/// even before the written list says so.
pub fn lines(entry: &Entry, choice: &ModelChoice) -> [String; 3] {
    let kind = match (entry.device, entry.via) { (_, Via::Key) => "Cloud via API key", (true, _) => "Local", _ => "Cloud via CLI" };
    let busy = entry.state == State::Loading || choice.fetch.percent(&entry.id).is_some();
    let state = match entry.state {
        _ if busy => "Downloading",
        State::Ready => "Ready",
        State::Missing if entry.device => "Not downloaded",
        State::Missing | State::Connect => "Not set up",
        State::Loading => "Downloading",
    };
    let place = if entry.device { "Runs on this Mac".to_string() } else { sent_to(&entry.name) };
    [kind.to_string(), state.to_string(), place]
}

/// "Your message and your rules are sent to" and the tool's name, the name cut with dots when it would not fit.
fn sent_to(name: &str) -> String {
    let room = line_room() - name_width(&format!("{SENT_TO} ")) - 4.0;
    format!("{SENT_TO} {}", fit_name(name, room))
}

impl StripLists {
    /// Line `i` of the info page now shown; empty when the model is gone.
    pub fn info_line(&self, i: usize) -> String {
        self.one_entry().map(|e| lines(&e, &self.config)).and_then(|l| l.get(i).cloned()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::model_states::Model;
    use crate::native::model_strip::strip_lists::Page;
    use crate::native::settings_pages::one_model::fixtures::{mixed, models_page};

    fn entry(id: &str, device: bool, state: State) -> Entry { Entry { id: id.into(), name: id.into(), device, state, via: Via::Nothing } }

    #[test]
    fn get_info_shows_kind_state_and_where_the_message_goes_for_each_model_and_state() {
        let choice = ModelChoice::default();
        let l = |e: &Entry| lines(e, &choice);
        assert_eq!(l(&Entry { name: "Instant".into(), ..entry("instant", true, State::Ready) }), ["Local", "Ready", "Runs on this Mac"]);
        assert_eq!(l(&entry("tiny", true, State::Missing)), ["Local", "Not downloaded", "Runs on this Mac"]);
        assert_eq!(l(&entry("tiny", true, State::Loading))[1], "Downloading");
        assert_eq!(l(&Entry { name: "Claude".into(), ..entry("claude", false, State::Ready) }), ["Cloud via CLI", "Ready", "Your message and your rules are sent to Claude"]);
        let mine = Entry { name: "Mine".into(), via: Via::Key, ..entry("own-mine", false, State::Ready) };
        assert_eq!(l(&mine), ["Cloud via API key", "Ready", "Your message and your rules are sent to Mine"]);
        assert_eq!(l(&Entry { via: Via::Tool, ..mine })[0], "Cloud via CLI");
        let gemini = Entry { name: "Gemini".into(), ..entry("gemini", false, State::Connect) };
        assert_eq!(l(&gemini), ["Cloud via CLI", "Not set up", "Your message and your rules are sent to Gemini"], "a tool that is not set up is never Ready");
        // A download the bar started shows as Downloading before the list says so.
        let mut busy = ModelChoice::default();
        busy.fetch.start("tiny");
        assert_eq!(lines(&entry("tiny", true, State::Missing), &busy)[1], "Downloading");
        // No line of any built-in model or state says nothing leaves the Mac.
        for m in [Model::Instant, Model::Claude, Model::Gemini, Model::Codex] {
            for st in [State::Ready, State::Missing, State::Connect, State::Loading] {
                for line in l(&Entry { name: m.name().into(), ..entry(&m.id(), !m.is_tool(), st) }) {
                    let low = line.to_lowercase();
                    assert!(!low.contains("never leaves") && !low.contains("nothing leaves") && !low.contains("smart"), "{line}");
                }
            }
        }
        // Through the page: the lines of the model whose page is open, and the page's rows hold no click.
        let mut c = models_page(mixed());
        c.thread.menu.lists.open_one(1);
        c.menu_row(0, 10.0);
        let lists = &c.thread.menu.lists;
        assert_eq!(lists.page, Page::Info);
        assert_eq!((lists.info_line(0).as_str(), lists.info_line(1).as_str(), lists.info_line(2).as_str()), ("Cloud via CLI", "Ready", "Your message and your rules are sent to Claude"));
        assert_eq!((lists.page_items(), lists.page_title()), (0, "Info"));
        c.menu_row(0, 11.0);
        assert!(c.take_posts().is_empty() && c.thread.menu.lists.page == Page::Info, "a line takes no click");
    }

    #[test]
    fn an_added_local_model_reads_local_and_runs_on_this_mac() {
        let list = serde_json::json!({ "modelList": [
            { "id": "instant", "name": "Instant", "group": "device", "state": "ready" },
            { "id": "own-notes", "name": "Notes", "group": "tool", "kind": "file", "state": "ready" },
            { "id": "own-smol", "name": "Smol", "group": "tool", "kind": "hub", "state": "missing" },
            { "id": "own-cloud", "name": "Cloud", "group": "tool", "kind": "key", "state": "ready" },
            { "id": "own-cli", "name": "Cli", "group": "tool", "kind": "tool", "state": "ready" },
        ] });
        let choice = ModelChoice::from_value(&list);
        let of = |id: &str| lines(&choice.entries().into_iter().find(|e| e.id == id).unwrap(), &choice);
        // A file and a download both read Local and say they run here; nothing is sent anywhere.
        assert_eq!(of("own-notes"), ["Local", "Ready", "Runs on this Mac"]);
        assert_eq!(of("own-smol"), ["Local", "Not downloaded", "Runs on this Mac"]);
        // The cloud ways are not touched by it.
        assert_eq!(of("own-cloud")[0], "Cloud via API key");
        assert_eq!(of("own-cli"), ["Cloud via CLI", "Ready", "Your message and your rules are sent to Cli"]);
        // The bar offers the ready local file, and a download that is not on this Mac yet is not offered.
        let offered = |id: &str| choice.added_offered().iter().any(|e| e.id == id);
        assert!(offered("own-notes") && !offered("own-smol"));
    }

    #[test]
    fn the_longest_info_line_fits_the_bar_and_a_long_name_ends_in_dots() {
        let choice = ModelChoice::default();
        let fits = |line: &str| name_width(line) <= line_room();
        for name in ["Instant", "Claude", "Gemini", "Codex"] {
            for st in [State::Ready, State::Missing, State::Connect, State::Loading] {
                for line in lines(&Entry { name: name.into(), ..entry(&name.to_lowercase(), name == "Instant", st) }, &choice) { assert!(fits(&line), "{line}"); }
            }
        }
        let long = "ABCDEFGHIJKLMNOPQRSTUVWXYZABCDEFGHIJKLMNOPQRSTUVWXYZ";
        let tool = lines(&Entry { name: long.into(), ..entry("long", false, State::Ready) }, &choice);
        assert!(tool[2].ends_with("...") && fits(&tool[2]), "{}", tool[2]);
        // The title of the page ends in dots too and stays inside the bar, back area and all.
        let list = serde_json::json!({ "modelList": [{ "id": "long", "name": long, "group": "device", "state": "ready" }, { "id": "claude", "name": "Claude", "group": "tool", "state": "ready" }] });
        let mut c = models_page(ModelChoice::from_value(&list));
        c.thread.menu.lists.open_one(0);
        let (lists, b) = (&c.thread.menu.lists, c.thread.menu.lists.back_area());
        assert!(lists.title().ends_with("...") && lists.title().len() < long.len(), "{}", lists.title());
        assert!(b.0 + b.2 <= BAR_W - ROWS_X, "the back area ends inside the bar: {}", b.0 + b.2);
    }
}
