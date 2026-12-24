//! Which added model the strip shows, its short name and icon, and how far the bar list is scrolled.
//! Names are kept for the whole run so a row's label can stay a plain `&'static str`.

use std::{collections::HashMap, sync::{LazyLock, Mutex}};

use crate::native::model_strip::model_states::{Entry, ALL};
use crate::native::model_strip::strip_lists::{Icon, Open, StripLists};
use crate::native::model_strip::strip_sizes::ROW_H;
use crate::native::settings_pages::page_sizes::MAX_ROWS;

/// The most letters a model's name shows with, its dots included.
pub const NAME_CHARS: usize = 14;

/// The text as a name that lives for the whole run; the same text gives the same name.
pub fn intern(text: &str) -> &'static str {
    static SEEN: LazyLock<Mutex<HashMap<String, &'static str>>> = LazyLock::new(Default::default);
    let mut seen = SEEN.lock().unwrap_or_else(|p| p.into_inner());
    *seen.entry(text.to_string()).or_insert_with(|| Box::leak(text.to_string().into_boxed_str()))
}

/// A name that fits the button and the rows: a long one is cut and ends in three dots.
pub fn fit_name(name: &str) -> String {
    if name.chars().count() <= NAME_CHARS { return name.to_string(); }
    let head: String = name.chars().take(NAME_CHARS - 3).collect();
    format!("{}...", head.trim_end())
}

impl StripLists {
    /// The added model in use, or none when a built-in model is. The pick just made wins over the
    /// settings; a pick that is gone or hidden gives way to the first built-in model that is ready,
    /// and when no built-in model is ready, to the first added one.
    pub fn shown_added(&self) -> Option<&Entry> {
        let offered = self.config.added_offered();
        let want = if self.picked.is_some() { None } else { self.picked_id.as_deref().or(self.config.chosen_id.as_deref()) };
        if let Some(e) = want.and_then(|id| offered.iter().copied().find(|e| e.id == id)) { return Some(e); }
        if ALL.into_iter().any(|m| self.config.is_set_up(m)) { None } else { offered.first().copied() }
    }

    /// The name the strip's button shows: an added model's name, cut when it is long.
    pub fn shown_name(&self) -> &'static str {
        self.shown_added().map_or_else(|| self.shown().name(), |e| intern(&fit_name(&e.name)))
    }

    /// The icon the strip's button shows: the cube for an added model.
    pub fn shown_icon(&self) -> Icon {
        if self.shown_added().is_some() { Icon::Cube } else { self.shown().icon() }
    }

    /// How many rows the bar list is scrolled up, from its scroll in points.
    pub fn list_offset(&self) -> usize {
        if self.open == Open::Models { (self.scroll / ROW_H).round().max(0.0) as usize } else { 0 }
    }

    /// How far the bar list scrolls: one row's height for each row past 8.
    pub fn list_max_scroll(&self) -> f64 { self.model_rows().len().saturating_sub(MAX_ROWS) as f64 * ROW_H }
}
