use leko_core::models::{policy_pack, PackKind};
use serde_json::Value;

const SAFETY_REASONS: &[&str] = &[
    "nsfw",
    "nsfw_visual",
    "nsfw_chunk_density",
    "nsfw_domain_purpose",
    "erotic_suggestive",
    "adult_content",
];

/// The plain spoken name for a block category. The 9 block packs use core's catalog name, so
/// the spoken reason and the pack list never drift apart.
fn category_phrase(key: &str) -> Option<&'static str> {
    match key {
        "nsfw" => Some("adult content"),
        "streaming" => Some("video streaming"),
        "news" => Some("news"),
        _ => policy_pack(key).filter(|pack| pack.kind == PackKind::Block).map(|pack| pack.spoken),
    }
}

/// Normalize a URL or domain string to a clean display hostname.
pub fn display_site(domain_or_url: &str) -> String {
    let raw = domain_or_url.trim();
    let host = if raw.contains("://") {
        url::Url::parse(raw)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_else(|| raw.to_string())
    } else {
        raw.split('/').next().unwrap_or(raw).to_string()
    };
    let clean = host
        .trim_start_matches("www.")
        .trim_end_matches('.')
        .to_string();
    if clean.is_empty() {
        "This site".to_string()
    } else {
        clean
    }
}

/// Deterministic spoken block sentence.
pub fn format_block_speech(
    domain_or_url: &str,
    reason: &str,
    rule_meta: Option<&Value>,
    pass_status: Option<&str>,
) -> String {
    let site = display_site(domain_or_url);
    let why = reason.trim();
    let suffix = match pass_status {
        Some("available") => " A Pass is available for this rule.",
        Some("cap_reached") | Some("used_all") => " You've used all the Passes for this rule.",
        _ => "",
    };

    if SAFETY_REASONS.contains(&why) || why.starts_with("hard_safety:nsfw") {
        return "This site is blocked by a safety filter.".to_string();
    }
    if matches!(why, "daemon_unavailable" | "daemon_timeout" | "daemon_error") {
        return format!("{site} is blocked because Leko couldn't check your rules.{suffix}");
    }

    if let Some(meta) = rule_meta {
        let mechanic = meta
            .get("mechanic")
            .and_then(Value::as_str)
            .unwrap_or("");
        let title = meta
            .get("rule_title")
            .or_else(|| meta.get("title"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let phrase = if title.is_empty() {
            "a rule".to_string()
        } else {
            format!("your rule called {title}")
        };
        let end_text = meta
            .get("end_text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let reset_text = meta
            .get("reset_text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let reset_clause = if reset_text.is_empty() {
            String::new()
        } else {
            format!(" Your limit resets {reset_text}.")
        };

        if mechanic == "time_limit" {
            return if !end_text.is_empty() {
                format!("{site} is blocked until {end_text} because you've reached {phrase}.{suffix}")
            } else {
                format!("{site} is blocked because you've reached {phrase}.{reset_clause}{suffix}")
            };
        }
        if mechanic == "session_limit" {
            return format!(
                "{site} is blocked because you've used all the visits allowed by {phrase}.{reset_clause}{suffix}"
            );
        }
        if mechanic == "allow_only" {
            let tail = if !end_text.is_empty() {
                format!("it's blocked until {end_text} by {phrase}.")
            } else if meta.get("always_on").and_then(Value::as_bool).unwrap_or(false) {
                format!("{phrase} blocks it.")
            } else {
                format!("it's blocked while {phrase} is active.")
            };
            return format!("{site} isn't one of your Allow-Only Websites, so {tail}{suffix}");
        }
        if !mechanic.is_empty() {
            return if !end_text.is_empty() {
                format!("{site} is blocked until {end_text} by {phrase}.{suffix}")
            } else if meta.get("always_on").and_then(Value::as_bool).unwrap_or(false) {
                format!("{site} is blocked by {phrase}.{suffix}")
            } else {
                format!("{site} is blocked while {phrase} is active.{suffix}")
            };
        }
        if !title.is_empty() {
            return format!("{site} is blocked by your rule called {title}.{suffix}");
        }
    }

    if let Some(cat) = category_phrase(why) {
        return format!("{site} is blocked because it's in the {cat} category.{suffix}");
    }
    format!("{site} is blocked.{suffix}")
}
