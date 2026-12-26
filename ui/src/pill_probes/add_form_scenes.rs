//! Scene keys of the picture tool for the add forms and the model page's "Remove": `form` ("key",
//! "tool", "hub" or "file") draws that add form empty, `form_filled: true` draws it with made-up
//! words in every row, `armed: true` turns the open model page's "Remove" into "Sure?" and
//! `form_long_path: true` gives the file form a path far wider than its row, `add_empty: true` draws the Add model page with no built-in model left to download.
//! Every key needs `"list": "menu"` so the page shows.

use crate::native::model_strip::model_states::ModelChoice;
use crate::native::model_strip::strip_lists::{Open, StripLists};
use crate::native::settings_pages::add_model::form::form_fields::{Field, Way};
use serde_json::{json, Value};

/// Applies this scene's keys to the bar's lists, after the keys that open a model's page.
pub(super) fn apply(lists: &mut StripLists, v: &Value) {
    let on = |key: &str| v.get(key).and_then(Value::as_bool) == Some(true);
    if on("add_empty") {
        let ready = json!({ "id": "instant", "name": "Instant", "group": "device", "state": "ready" });
        lists.follow(ModelChoice::from_value(&json!({ "modelList": [ready], "addModels": [] })));
        (lists.open, lists.page) = (Open::Menu, Default::default());
        lists.show_models_page();
        lists.show_add_page();
    }
    let way = match v.get("form").and_then(Value::as_str) {
        Some("key") => Some(Way::Key),
        Some("tool") => Some(Way::Tool),
        Some("hub") => Some(Way::Hub),
        Some("file") => Some(Way::File),
        _ => None,
    };
    if let Some(way) = way {
        lists.open = Open::Menu;
        lists.open_form(way);
        if on("form_filled") { fill(lists, way); }
        if on("form_long_path") && way == Way::File { lists.form.as_mut().map(|f| f.picked(Some(format!("/tmp/{}made-up-model-name-q4.gguf", "made-up-folder/".repeat(12))))); }
    }
    if on("armed") { lists.one.armed = Some(0.0); }
}

/// Made-up words in every row that takes text (and a made-up file for the file form).
fn fill(lists: &mut StripLists, way: Way) {
    let Some(form) = lists.form.as_mut() else { return };
    for (row, field) in form.rows().into_iter().enumerate() {
        if matches!(field, Field::Service | Field::Send | Field::File) { continue; }
        form.tap(row);
        form.paste(if field == Field::Key { "made-up-key-123" } else { "made-up-words" });
    }
    if way == Way::File { form.picked(Some("/tmp/made-up-model.gguf".to_string())); }
}

#[cfg(test)]
mod tests {
    use super::super::render_check::Scene;
    use serde_json::json;

    #[test]
    fn the_add_form_scene_keys_draw_an_empty_and_a_filled_form_a_sure_pill_and_a_short_add_page() {
        let dir = std::env::temp_dir().join(format!("leko-add-form-scenes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut scene = Scene::new();
        scene.play(&json!({ "t": 0.0, "msgs": [{ "type": "reply_card", "text": "Two items.", "query": "What is on my list?" }], "footer": true }));
        let mut shots = Vec::new();
        for (name, keys) in [("empty", json!({ "form": "key" })), ("filled", json!({ "form": "key", "form_filled": true })), ("sure", json!({ "one_model": true, "armed": true })), ("add", json!({ "add_empty": true }))] {
            let file = dir.join(format!("{name}.png"));
            let mut s = json!({ "t": 400.0, "footer": true, "theme": "dark", "model": "instant", "list": "menu", "png": file.to_str().unwrap() });
            s.as_object_mut().unwrap().extend(keys.as_object().unwrap().clone());
            let out = scene.play(&s);
            assert_eq!(out["layout"]["bar"]["list"], json!("Menu"), "{name}: {out}");
            assert_eq!(out["render"]["png"], json!(file.to_str().unwrap()), "{name}: {out}");
            shots.push(std::fs::read(&file).unwrap());
        }
        for i in 0..shots.len() { for j in i + 1..shots.len() { assert_ne!(shots[i], shots[j], "scenes {i} and {j} look the same"); } }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
