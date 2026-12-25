//! The listed models as the settings file shows them: extra rows in `modelList` for those that
//! are ready, loading or tried this session, and the key `addModels` for those that are not on
//! this Mac and have no row. The state of a download lives in one shared value.

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use leko_core::model_catalog::{size_text, Catalog};
use serde_json::{json, Value};

use crate::model_choice::model_list::device_ready;

/// The key that holds the models the Add model page offers.
pub const ADD_KEY: &str = "addModels";

/// Which listed models are downloading (or waiting) and which were tried since the service started.
#[derive(Clone, Debug, Default)]
pub struct Activity {
    pub loading: Vec<String>,
    pub tried: Vec<String>,
}

pub type SharedActivity = Arc<Mutex<Activity>>;

/// The activity of the running service.
pub fn live_activity() -> SharedActivity {
    static LIVE: OnceLock<SharedActivity> = OnceLock::new();
    LIVE.get_or_init(|| Arc::new(Mutex::new(Activity::default()))).clone()
}

/// What to add to the saved list: rows for `modelList` and the entries of `addModels`.
#[derive(Clone, Debug, Default)]
pub struct ListExtras {
    pub rows: Vec<Value>,
    pub add: Vec<Value>,
    /// Rows put after every other row: the models the user added.
    pub tail: Vec<Value>,
    /// The ids downloading now, so an added local model can show `loading`.
    pub loading: Vec<String>,
}

impl ListExtras {
    pub fn build(catalog: &Catalog, models_dir: &Path, activity: &Activity) -> ListExtras {
        let mut extras = ListExtras { loading: activity.loading.clone(), ..ListExtras::default() };
        for e in &catalog.entries {
            let state = if activity.loading.contains(&e.id) { "loading" }
                else if device_ready(&models_dir.join(&e.folder)) { "ready" }
                else if activity.tried.contains(&e.id) { "missing" }
                else {
                    extras.add.push(json!({ "id": e.id, "name": e.name, "size": size_text(e.total_bytes()) }));
                    continue;
                };
            extras.rows.push(json!({ "id": e.id, "name": e.name, "group": "device", "state": state }));
        }
        extras
    }

    /// The extras of the running service: the built-in list, the real folder, the shared activity.
    pub fn live() -> ListExtras {
        let activity = live_activity().lock().map(|a| a.clone()).unwrap_or_default();
        let place = crate::model_choice::picked_model::here();
        ListExtras::build(&place.catalog, &place.models_dir, &activity)
    }

    /// The saved list with the extra rows placed right after Instant (the first entry).
    pub fn merged(&self, list: Value) -> Value {
        let mut items = list.as_array().cloned().unwrap_or_default();
        let at = items.iter().position(|e| e["id"] == "instant").map_or(items.len(), |i| i + 1);
        items.splice(at..at, self.rows.iter().cloned());
        items.extend(self.tail.iter().cloned());
        Value::Array(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_list_adds_nothing_and_rows_follow_instant() {
        let none = ListExtras::build(&Catalog::default(), Path::new("/nonexistent"), &Activity::default());
        let base = json!([{"id":"instant"},{"id":"claude"}]);
        assert_eq!(none.merged(base.clone()), base);
        let extras = ListExtras { rows: vec![json!({"id":"tiny"})], ..ListExtras::default() };
        assert_eq!(extras.merged(base), json!([{"id":"instant"},{"id":"tiny"},{"id":"claude"}]));
    }
}
