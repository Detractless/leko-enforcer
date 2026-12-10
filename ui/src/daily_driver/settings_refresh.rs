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
    fn invalid_anchor_is_ignored() {
        let before = settings("dark", "bottom-center", false);
        let after = settings("light", "nowhere", false);
        let update = detect_changes(&before, &after);
        assert_eq!(update.anchor, None);
        assert_eq!(update.anchor_script, None);
        assert_eq!(update.theme_script.as_deref(), Some("document.body.dataset.theme='light';"));
    }
}
