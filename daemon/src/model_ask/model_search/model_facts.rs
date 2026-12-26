//! Reads the plain facts of a model out of a Hugging Face answer (a list row or a model page):
//! who made the model, who made the file, since when it is on Hugging Face and its license. The
//! maker comes from the `base_model:quantized:owner/model` tag; without it the author is the
//! maker. A fact that is missing or odd is left out, never guessed. Every text is cleaned and cut.

use serde_json::{json, Map, Value};

use super::net_text::clean;

const NAME_MAX: usize = 60;
const LICENSE_MAX: usize = 40;

fn tags(model: &Value) -> Vec<&str> {
    model.get("tags").and_then(Value::as_array).map(|t| t.iter().filter_map(Value::as_str).collect()).unwrap_or_default()
}

fn owner_of(repo: &str) -> Option<String> {
    let owner = clean(repo.split('/').next()?, NAME_MAX);
    (!owner.is_empty() && repo.contains('/')).then_some(owner)
}

/// The number of parameters (`gguf.total`); this is a count, never a size in bytes.
pub fn params(model: &Value) -> Option<u64> { model.get("gguf")?.get("total")?.as_u64().filter(|n| *n > 0) }

/// The date part of `createdAt` when it is a real day (year-month-day, month 1 to 12, a day the
/// month has), else nothing. A word, a piece of page code or a day that never was gives no date.
pub fn since(model: &Value) -> Option<String> {
    let day: String = model.get("createdAt")?.as_str()?.chars().take(10).collect();
    let digits = |s: &str, n: usize| s.len() == n && s.chars().all(|c| c.is_ascii_digit());
    let parts: Vec<&str> = day.split('-').collect();
    if !(parts.len() == 3 && digits(parts[0], 4) && digits(parts[1], 2) && digits(parts[2], 2)) { return None; }
    let (y, m, d): (u32, u32, u32) = (parts[0].parse().ok()?, parts[1].parse().ok()?, parts[2].parse().ok()?);
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let last = match m { 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31, 4 | 6 | 9 | 11 => 30, 2 => 28 + u32::from(leap), _ => return None };
    (y >= 1 && (1..=last).contains(&d)).then_some(day)
}

/// The facts as `maker`, `author` (only when it differs), `since` and `license`.
pub fn facts(model: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    let author = model.get("author").and_then(Value::as_str).map(|a| clean(a, NAME_MAX)).filter(|a| !a.is_empty());
    let from_tag = tags(model).iter().find_map(|t| t.strip_prefix("base_model:quantized:").and_then(owner_of));
    let maker = from_tag.or_else(|| author.clone());
    if let Some(m) = &maker { out.insert("maker".into(), json!(m)); }
    if let Some(a) = author.filter(|a| Some(a) != maker.as_ref()) { out.insert("author".into(), json!(a)); }
    if let Some(day) = since(model) { out.insert("since".into(), json!(day)); }
    let license = tags(model).iter().find_map(|t| t.strip_prefix("license:")).map(|l| clean(l, LICENSE_MAX)).filter(|l| !l.is_empty());
    if let Some(l) = license { out.insert("license".into(), json!(l)); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_maker_comes_from_the_base_model_tag_and_odd_facts_are_left_out() {
        let m = json!({ "author": "unsloth", "createdAt": "2025-04-29T10:00:00.000Z", "tags": ["gguf", "license:apache-2.0", "base_model:quantized:Qwen/Qwen3-4B"], "gguf": { "total": 4000000000u64 } });
        let f = facts(&m);
        assert_eq!((f["maker"].as_str(), f["author"].as_str(), f["since"].as_str(), f["license"].as_str()), (Some("Qwen"), Some("unsloth"), Some("2025-04-29"), Some("apache-2.0")));
        assert_eq!(params(&m), Some(4_000_000_000));
        let plain = facts(&json!({ "author": "ggml-org", "createdAt": "soon", "tags": [] }));
        assert_eq!((plain["maker"].as_str(), plain.get("author"), plain.get("since"), plain.get("license")), (Some("ggml-org"), None, None, None));
        assert!(facts(&json!({})).is_empty());
    }
}
