//! One model's own page (back arrow, the model's name, "Get info", a line, "Remove") and the
//! info page under it. The page belongs to a model by its id, so a new read of the settings keeps
//! it on the same model. The rows, state and keys are in `option_rows`, the three info lines in
//! `info_lines` and, on macOS, the drawing in `option_layers`.

pub mod info_lines;
pub mod option_rows;
#[cfg(target_os = "macos")]
pub mod option_layers;

use super::page_rows::{Action, PageRow};
use crate::native::model_strip::strip_lists::{ModelChoice, Page, StripLists};

/// The page's model by id, the Models list's scroll to step back to, and the time (ms) until
/// which a click is ignored after "Remove", so a double click cannot reach the list under it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OneModel { pub id: Option<String>, pub back_scroll: f64, pub quiet_until: f64 }

/// The rows of the model's page, or of the info page: three quiet lines with no click.
pub fn rows(page: Page) -> Vec<PageRow> {
    if page == Page::Info { return (0..3).map(PageRow::Quiet).collect(); }
    vec![PageRow::Item(Action::GetInfo), PageRow::Line, PageRow::Item(Action::Remove)]
}

/// A written list for the probe's scenes: Claude's page, or its info page, over four models.
pub fn scene(lists: &mut StripLists, info: bool) {
    let e = |id: &str, name: &str, group: &str, st: &str| serde_json::json!({ "id": id, "name": name, "group": group, "state": st });
    let list = serde_json::json!({ "modelList": [e("instant", "Instant", "device", "ready"), e("claude", "Claude", "tool", "ready"), e("gemini", "Gemini", "tool", "connect"), e("codex", "Codex", "tool", "ready")] });
    lists.follow(ModelChoice::from_value(&list));
    lists.show_models_page();
    lists.open_one(1);
    if info { lists.page = Page::Info; }
}

#[cfg(test)]
pub(crate) mod fixtures {
    use crate::native::controller::Controller;
    use crate::native::model_strip::strip_lists::{ModelChoice, Open, Page};
    use serde_json::{json, Value};

    pub fn entry(id: &str, name: &str, group: &str, state: &str) -> Value { json!({ "id": id, "name": name, "group": group, "state": state }) }

    /// Instant and Codex ready, Claude ready, Gemini not set up.
    pub fn mixed() -> ModelChoice {
        ModelChoice::from_value(&json!({ "modelList": [entry("instant", "Instant", "device", "ready"), entry("claude", "Claude", "tool", "ready"), entry("gemini", "Gemini", "tool", "connect"), entry("codex", "Codex", "tool", "ready")] }))
    }

    /// The Models page open over `choice`, the voice's posts drained.
    pub fn models_page(choice: ModelChoice) -> Controller {
        let mut c = Controller::new(false);
        c.click_down(0.0);
        c.thread.menu.lists.follow(choice);
        c.menu_toggle();
        c.menu_row(1, 1.0);
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Models));
        c.take_posts();
        c
    }
}
