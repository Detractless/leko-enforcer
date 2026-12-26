use crate::corner_column::Corner;
use crate::native::model_strip::strip_lists::ModelChoice;
use crate::native::settings_pages::page_rows::TimeChoice;
use crate::timer_poll::PillSettings;

const ANCHORS: [&str; 6] = [
    "top-left", "top-center", "top-right",
    "bottom-left", "bottom-center", "bottom-right",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsUpdate {
    pub theme_script: Option<String>,
    pub quiet_script: Option<String>,
    pub anchor_script: Option<String>,
    pub anchor: Option<String>,
    /// The new mute choice, when the voice service changed it.
    pub mute: Option<bool>,
    /// The new chat column corner, only when it changed.
    pub corner: Option<Corner>,
    /// The new model choice and set-up tools, only when they changed.
    pub models: Option<ModelChoice>,
    /// The new time style, only when it changed.
    pub time_style: Option<TimeChoice>,
}

pub fn valid_anchor(value: &str) -> bool {
    ANCHORS.contains(&value)
}

fn js_literal(value: &str) -> String {
    let mut escaped = String::new();
    for ch in value.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '\'' => escaped.push_str("\\'"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

pub fn theme_script(theme: &str) -> String {
    format!("document.body.dataset.theme='{}';", js_literal(theme))
}

pub fn quiet_script(quiet: bool) -> String {
    format!("window.__leko_config.quietTimer={};", quiet)
}

pub fn anchor_script(anchor: &str) -> String {
    format!("document.body.dataset.anchor='{}';", js_literal(anchor))
}

pub fn detect_changes(previous: &PillSettings, current: &PillSettings) -> SettingsUpdate {
    let mut update = SettingsUpdate::default();
    if previous.theme != current.theme {
        update.theme_script = Some(theme_script(&current.theme));
    }
    if previous.quiet != current.quiet {
        update.quiet_script = Some(quiet_script(current.quiet));
    }
    if previous.mute_voice != current.mute_voice {
        update.mute = Some(current.mute_voice);
    }
    if previous.thread_corner != current.thread_corner {
        update.corner = Some(current.thread_corner);
    }
    if previous.time_style != current.time_style {
        update.time_style = Some(current.time_style);
    }
    if previous.models != current.models {
        update.models = Some(current.models.clone());
    }
    if current.anchor != previous.anchor && valid_anchor(&current.anchor) {
        update.anchor_script = Some(anchor_script(&current.anchor));
        update.anchor = Some(current.anchor.clone());
    }
    update
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(theme: &str, anchor: &str, quiet: bool) -> PillSettings {
        PillSettings {
            theme: theme.to_string(),
            anchor: anchor.to_string(),
            quiet,
            ..PillSettings::default()
        }
    }

    #[test]
    fn theme_only_change_emits_theme_script_without_anchor_change() {
        let before = settings("dark", "bottom-center", false);
        let after = settings("light", "bottom-center", false);
        let update = detect_changes(&before, &after);
        assert_eq!(update.theme_script.as_deref(), Some("document.body.dataset.theme='light';"));
        assert_eq!(update.quiet_script, None);
        assert_eq!(update.anchor_script, None);
        assert_eq!(update.anchor, None);
    }

    #[test]
    fn quiet_and_threshold_changes_leave_anchor_untouched() {
        let before = settings("dark", "top-right", false);
        let mut after = settings("dark", "top-right", true);
        after.threshold_minutes = 5;
        let update = detect_changes(&before, &after);
        assert_eq!(update.quiet_script.as_deref(), Some("window.__leko_config.quietTimer=true;"));
        assert_eq!(update.theme_script, None);
        assert_eq!(update.anchor, None);
    }

    #[test]
    fn anchor_change_emits_anchor_script_and_value() {
        let before = settings("dark", "bottom-center", false);
        let after = settings("dark", "top-left", false);
        let update = detect_changes(&before, &after);
        assert_eq!(update.anchor_script.as_deref(), Some("document.body.dataset.anchor='top-left';"));
        assert_eq!(update.anchor.as_deref(), Some("top-left"));
        assert_eq!(update.theme_script, None);
    }

    #[test]
    fn a_thread_corner_change_is_picked_up_without_a_restart() {
        let dir = std::env::temp_dir().join(format!("leko-corner-refresh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pill-config.json");
        let read = || crate::timer_poll::read_config(&dir);

        std::fs::write(&path, r#"{"theme":"dark"}"#).unwrap();
        let before = read();
        assert_eq!(before.thread_corner, Corner::BottomRight);
        std::fs::write(&path, r#"{"theme":"dark","threadCorner":"bottom-left"}"#).unwrap();
        let after = read();
        assert_eq!(detect_changes(&before, &after).corner, Some(Corner::BottomLeft));
        assert_eq!(detect_changes(&after, &read()).corner, None);

        std::fs::write(&path, r#"{"theme":"dark","threadCorner":"top-right"}"#).unwrap();
        let typo = read();
        assert_eq!(typo.thread_corner, Corner::BottomRight);
        assert_eq!(detect_changes(&after, &typo).corner, Some(Corner::BottomRight));
        assert_eq!(detect_changes(&before, &typo).corner, None);

        // The change is still detected and saved; where the bar opens no longer reads it.
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_chosen_model_change_is_picked_up_without_a_restart() {
        use crate::native::model_strip::strip_lists::{Model, StripLists};
        let dir = std::env::temp_dir().join(format!("leko-model-refresh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pill-config.json");
        let read = || crate::timer_poll::read_config(&dir);
        std::fs::write(&path, r#"{"chosenModel":"instant","modelTools":["claude"]}"#).unwrap();
        let first = read();
        let mut strip = StripLists::default();
        strip.follow(first.models.clone());
        assert_eq!((strip.shown(), strip.model_rows()[0].hint.as_str(), strip.model_rows()[1].hint.as_str()), (Model::Instant, "Cloud via CLI", "not set up"));
        assert_eq!(detect_changes(&first, &read()).models, None, "nothing changed");
        // The file now chooses Claude and sets up Gemini: both show without a restart.
        std::fs::write(&path, r#"{"chosenModel":"claude","modelTools":["claude","gemini"]}"#).unwrap();
        let second = read();
        let update = detect_changes(&first, &second);
        assert_eq!(update.models.as_ref(), Some(&second.models));
        strip.follow(update.models.unwrap());
        assert_eq!(strip.shown(), Model::Claude);
        assert_eq!(strip.model_rows().iter().map(|r| r.hint.as_str()).collect::<Vec<_>>(), ["Local on disk", "Cloud via CLI", "not set up"]);
        // The tool goes away while the app runs: the strip falls back to Instant.
        std::fs::write(&path, r#"{"chosenModel":"claude","modelTools":[]}"#).unwrap();
        let third = read();
        strip.follow(detect_changes(&second, &third).models.expect("a change"));
        assert_eq!(strip.shown(), Model::Instant);
        assert_eq!(strip.model_rows().iter().map(|r| r.hint.as_str()).collect::<Vec<_>>(), ["not set up"; 3], "the open list shows the new words at once");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn invalid_anchor_is_ignored() {
        let before = settings("dark", "bottom-center", false);
        let after = settings("light", "nowhere", false);
        let update = detect_changes(&before, &after);
        assert_eq!(update.anchor, None);
        assert_eq!(update.anchor_script, None);
        assert_eq!(update.theme_script.as_deref(), Some("document.body.dataset.theme='light';"));
    }
}
