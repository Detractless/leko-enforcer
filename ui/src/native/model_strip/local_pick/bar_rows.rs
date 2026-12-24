//! The bar's list built from the model list: the on-device models first (Instant, then the added
//! ones in list order), then the outside tools in their fixed order. A tap sends the row's word.

use super::picked_added::{fit_name, intern};
use crate::native::model_strip::model_states::ALL;
use crate::native::model_strip::strip_lists::{Icon, ListRow, Open, StripLists};

impl StripLists {
    /// The other models, with their hints. After a list is written only the models that are ready
    /// and not hidden are listed; an older file lists the four built-in models.
    pub fn model_rows(&self) -> Vec<ListRow> {
        let added_shown = self.shown_added().map(|e| e.id.as_str());
        let (shown, legacy) = (if added_shown.is_none() { Some(self.shown()) } else { None }, self.config.list.is_none());
        let built_in = ALL.into_iter().filter(|m| Some(*m) != shown && (legacy || self.config.is_set_up(*m))).map(|m| {
            let ready = self.config.is_set_up(m);
            let hint = if !m.is_tool() { "on this Mac".to_string() } else if ready { format!("sends your message to {}", m.name()) } else { "not set up".to_string() };
            ListRow { label: m.name(), hint, icon: Some(m.icon()), dim: !ready, model: Some(m), word: m.word() }
        });
        let (device, tools): (Vec<ListRow>, Vec<ListRow>) = built_in.partition(|r| r.model.is_some_and(|m| !m.is_tool()));
        let added = self.config.added_offered().into_iter().filter(|e| Some(e.id.as_str()) != added_shown).map(|e| {
            ListRow { label: intern(&fit_name(&e.name)), hint: "on this Mac".to_string(), icon: Some(Icon::Cube), dim: false, model: None, word: intern(&format!("model_{}", e.id)) }
        });
        device.into_iter().chain(added).chain(tools).collect()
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
