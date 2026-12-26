//! The bar's list built from the model list: the on-device models first (Instant, then the added
//! ones in list order), then the outside tools in their fixed order. A tap sends the row's word.

use super::picked_added::{fit_name, intern};
use crate::native::model_strip::model_states::{Entry, Via, ALL};
use crate::native::model_strip::strip_lists::{Icon, ListRow, Open, StripLists};
use crate::native::model_strip::strip_sizes::{self, StripHit, ROW_H};
use crate::native::settings_pages::page_rows::{Action, PageRow};
use crate::native::settings_pages::page_sizes::{self, MAX_ROWS};

/// The three hints a row can carry, written once for every row.
pub const HINT_LOCAL: &str = "Local on disk";
pub const HINT_CLOUD: &str = "Cloud via CLI";
pub const HINT_CLOUD_KEY: &str = "Cloud via API";
pub const HINT_NOT_SET_UP: &str = "not set up";

impl ListRow {
    /// True for a model that runs on this Mac: Instant and every added one.
    pub fn is_local(&self) -> bool { self.model.map_or(self.hint == HINT_LOCAL, |m| !m.is_tool()) }
}

impl StripLists {
    /// The one row list of the open model list: a row for each model, and one line between the
    /// last local row and the first cloud row when the list holds both kinds.
    pub fn list_parts(&self) -> Vec<PageRow> {
        let rows = self.model_rows();
        let locals = rows.iter().filter(|r| r.is_local()).count();
        let mut parts: Vec<PageRow> = (0..rows.len()).map(|i| PageRow::Item(Action::Entry(i))).collect();
        if locals > 0 && locals < rows.len() { parts.insert(locals, PageRow::Line); }
        parts
    }

    /// The height the open model list adds to the strip, line included; none when it is shut.
    pub fn list_extra(&self) -> f64 {
        if self.open == Open::Models { strip_sizes::list_extra_of(&self.list_parts()) } else { 0.0 }
    }

    /// What a bar point is over: the open model list's rows and line come from the one row list.
    pub fn bar_hit(&self, x: f64, y: f64) -> Option<StripHit> {
        if self.open != Open::Models { return strip_sizes::hit(x, y, self.open_rows(), self.shown_name()); }
        strip_sizes::list_hit(&self.list_parts(), self.list_offset(), x, y, self.shown_name())
    }

    /// Where the rows drawn now sit (the top of each of the 8 at most, from the first one shown)
    /// and the top of the line when it is in view; both in bar points.
    pub fn list_places(&self) -> (Vec<f64>, Option<f64>) {
        if self.open != Open::Models { return (Vec::new(), None); }
        let (parts, first) = (self.list_parts(), self.list_offset());
        let up = first as f64 * ROW_H;
        let ys = (first..first + MAX_ROWS).map_while(|i| page_sizes::row_rect_of(&parts, i).map(|r| r.1 - up)).collect();
        // The line sits above the first cloud row: in view while that row is within one row of the window.
        let above = parts.iter().position(|p| *p == PageRow::Line).filter(|at| (first..=first + MAX_ROWS).contains(at));
        let line = above.and_then(|_| page_sizes::line_rects_of(&parts).first().map(|l| l.1 - up));
        (ys, line)
    }

    /// The other models, with their hints. After a list is written only the models that are ready
    /// and not hidden are listed; an older file lists the four built-in models.
    pub fn model_rows(&self) -> Vec<ListRow> {
        let added_shown = self.shown_added().map(|e| e.id.as_str());
        let (shown, legacy) = (if added_shown.is_none() { Some(self.shown()) } else { None }, self.config.list.is_none());
        let built_in = ALL.into_iter().filter(|m| Some(*m) != shown && (legacy || self.config.is_set_up(*m))).map(|m| {
            let ready = self.config.is_set_up(m);
            let hint = if !m.is_tool() { HINT_LOCAL } else if ready { HINT_CLOUD } else { HINT_NOT_SET_UP }.to_string();
            ListRow { label: m.name(), hint, icon: Some(m.icon()), dim: !ready, model: Some(m), word: m.word() }
        });
        let (device, tools): (Vec<ListRow>, Vec<ListRow>) = built_in.partition(|r| r.model.is_some_and(|m| !m.is_tool()));
        let (cloud, local): (Vec<&Entry>, Vec<&Entry>) = self.config.added_offered().into_iter().filter(|e| Some(e.id.as_str()) != added_shown).partition(|e| e.via != Via::Nothing);
        let row = |e: &&Entry| {
            let hint = match e.via { Via::Key => HINT_CLOUD_KEY, Via::Tool => HINT_CLOUD, Via::Nothing => HINT_LOCAL };
            ListRow { label: intern(&fit_name(&e.name)), hint: hint.to_string(), icon: Some(Icon::Cube), dim: false, model: None, word: intern(&format!("model_{}", e.id)) }
        };
        device.into_iter().chain(local.iter().map(row)).chain(tools).chain(cloud.iter().map(row)).collect()
    }

    /// A tap on model row `row` of the list as shown (scrolled rows count): the model goes into the
    /// strip at once, the list folds and the plain word to send comes back. A row that is not set
    /// up does nothing.
    pub fn pick(&mut self, row: usize) -> Option<&'static str> {
        if self.open != Open::Models { return None; }
        let item = self.model_rows().into_iter().nth(row + self.list_offset()).filter(|r| !r.dim)?;
        (self.picked, self.picked_id) = (item.model, if item.model.is_none() { item.word.strip_prefix("model_").map(str::to_string) } else { None });
        (self.open, self.scroll) = (Open::Folded, 0.0);
        Some(item.word)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::strip_lists::ModelChoice;
    use serde_json::json;

    /// A written list of (id, group, state); `chosen` is in use.
    fn written(chosen: &str, entries: &[(&str, &str, &str)]) -> StripLists {
        let list: Vec<_> = entries.iter().map(|(id, group, state)| json!({"id": id, "name": id, "group": group, "state": state})).collect();
        let mut lists = StripLists::default();
        lists.follow(ModelChoice::from_value(&json!({"chosenModel": chosen, "modelList": list})));
        lists
    }

    /// The row list as text: a row is its label, the line is "-".
    fn shape(lists: &StripLists) -> Vec<String> {
        let mut rows = lists.model_rows().into_iter().map(|r| r.label.to_string());
        lists.list_parts().iter().map(|p| if *p == PageRow::Line { "-".to_string() } else { rows.next().unwrap_or_default() }).collect()
    }

    #[test]
    fn added_cloud_models_are_listed_below_the_tools_with_their_kind() {
        let item = |id: &str, group: &str, kind: Option<&str>| {
            let mut v = json!({"id": id, "name": id, "group": group, "state": "ready"});
            if let Some(k) = kind { v["kind"] = json!(k); }
            v
        };
        let list = vec![item("instant", "device", None), item("qwen", "device", None), item("claude", "tool", None), item("own-keyed", "tool", Some("key")), item("own-cli", "tool", Some("tool"))];
        let mut lists = StripLists::default();
        lists.follow(ModelChoice::from_value(&json!({"chosenModel": "instant", "modelList": list})));
        let rows = lists.model_rows();
        let seen: Vec<(&str, &str)> = rows.iter().map(|r| (r.label, r.hint.as_str())).collect();
        assert_eq!(seen, [("qwen", HINT_LOCAL), ("Claude", HINT_CLOUD), ("own-keyed", HINT_CLOUD_KEY), ("own-cli", HINT_CLOUD)]);
        assert!(rows.iter().skip(2).all(|r| !r.is_local()) && rows[0].is_local());
        assert_eq!(shape(&lists), ["qwen", "-", "Claude", "own-keyed", "own-cli"]);
        assert_eq!(rows[2].word, "model_own-keyed");
    }

    #[test]
    fn an_added_local_model_is_listed_with_the_local_ones_with_the_hint_local() {
        let item = |id: &str, group: &str, kind: &str| json!({"id": id, "name": id, "group": group, "kind": kind, "state": "ready"});
        let list = vec![item("instant", "device", "builtin"), item("own-mine", "tool", "file"), item("own-smol", "tool", "hub"), item("claude", "tool", "builtin"), item("own-keyed", "tool", "key")];
        let mut lists = StripLists::default();
        lists.follow(ModelChoice::from_value(&json!({"chosenModel": "instant", "modelList": list})));
        let rows = lists.model_rows();
        let seen: Vec<(&str, &str)> = rows.iter().map(|r| (r.label, r.hint.as_str())).collect();
        assert_eq!(seen, [("own-mine", HINT_LOCAL), ("own-smol", HINT_LOCAL), ("Claude", HINT_CLOUD), ("own-keyed", HINT_CLOUD_KEY)]);
        assert!(rows[0].is_local() && rows[1].is_local() && !rows[3].is_local());
        assert_eq!(rows[0].word, "model_own-mine");
    }

    #[test]
    fn one_line_sits_between_the_local_rows_and_the_cloud_rows_only_when_both_show() {
        let all = [("instant", "device", "ready"), ("qwen", "device", "ready"), ("tiny", "device", "ready"), ("claude", "tool", "ready"), ("gemini", "tool", "connect"), ("codex", "tool", "ready")];
        // Instant in use and nothing added: only tools, so no line above the first tool.
        let tools = written("instant", &[all[0], all[3], all[4], all[5]]);
        assert_eq!(shape(&tools), ["Claude", "Codex"], "a list of one kind has no line");
        assert!(!tools.list_parts().contains(&PageRow::Line));
        // A cloud model in use with three added models listed: one line between the groups.
        let mixed = written("claude", &[all[0], all[1], all[2], ("big", "device", "ready"), all[3], all[5]]);
        assert_eq!(shape(&mixed), ["Instant", "qwen", "tiny", "big", "-", "Codex"]);
        // Instant in use with one added model and a tool: the line sits under the added one.
        assert_eq!(shape(&written("instant", &[all[0], all[1], all[3]])), ["qwen", "-", "Claude"]);
        // Only local rows (no tool is ready): no line below the last one.
        assert_eq!(shape(&written("instant", &[all[0], all[1], all[2], ("claude", "tool", "connect")])), ["qwen", "tiny"]);
        // The older file lists the four built-in models: Instant over the tools, one line.
        let mut old = StripLists::default();
        old.follow(ModelChoice::from_value(&json!({"chosenModel": "claude", "modelTools": ["claude"]})));
        assert_eq!(shape(&old), ["Instant", "-", "Gemini", "Codex"]);
        for lists in [&tools, &mixed, &old] {
            let parts = lists.list_parts();
            assert!(parts.iter().filter(|p| **p == PageRow::Line).count() <= 1, "never more than one line");
            assert!(parts.first() != Some(&PageRow::Line) && parts.last() != Some(&PageRow::Line), "the line has a row on each side");
        }
    }
}
