//! The `search` word: one read-only list of GGUF text models from Hugging Face. With no words it
//! is the first list: the popular ones that fit this Mac, left without names that say uncensored,
//! abliterated or heretic, without models under 1 billion parameters and without models too big
//! for this Mac. With words it is what Hugging Face finds for them, nothing hidden: a model too
//! big is marked `too_big` and cannot be added. Sizes are guesses and say "about". All text from
//! the web is untrusted: it is cleaned and cut before it is printed.

use leko_core::model_catalog::local_entry;
use serde_json::{json, Value};

use super::fit_guess;
use super::hub_fetch::{limit, Hub};
use super::model_facts;
use super::net_text::clean;
use crate::fail::Fail;
use crate::model_hub::{hub_answer, mac_limits};
use crate::options::Options;

/// Models Leko itself has tried, by repo name. It starts empty; nothing is claimed without a name here.
pub const TESTED: &[&str] = &[];
const LIST: &str = "/api/models?filter=gguf&pipeline_tag=text-generation&sort=downloads&limit=60&expand[]=gguf&expand[]=author&expand[]=createdAt&expand[]=downloads&expand[]=tags&expand[]=gated&expand[]=siblings";
const WORDS_MAX: usize = 100;
const FIRST_MAX: usize = 20;
const FOUND_MAX: usize = 40;
const LEFT_OUT: [&str; 3] = ["uncensored", "abliterated", "heretic"];
const ONE_BILLION: u64 = 1_000_000_000;

/// "Qwen3-4B-GGUF" is "Qwen3 4B"; a dash stays between a word and its version ("Phi-4 mini instruct").
pub fn display_name(repo: &str) -> String {
    let last = repo.rsplit('/').next().unwrap_or(repo);
    let lower = last.to_ascii_lowercase();
    let stem = if lower.ends_with("-gguf") { &last[..last.len() - 5] } else { last };
    let mut out = String::new();
    let mut prev = "";
    for (i, seg) in stem.split('-').filter(|s| !s.is_empty()).enumerate() {
        let version = seg.chars().next().is_some_and(|c| c.is_ascii_digit()) && seg.chars().all(|c| c.is_ascii_digit() || c == '.');
        if i > 0 { out.push(if version && prev.chars().all(char::is_alphabetic) { '-' } else { ' ' }); }
        out.push_str(seg);
        prev = seg;
    }
    clean(&out, 60)
}

/// "LiquidAI_LFM2.5 1.2B" is "LFM2.5 1.2B" when the part before the underscore is the maker or the file's author.
pub fn without_maker_prefix(name: &str, maker: Option<&str>, author: Option<&str>) -> String {
    let Some((head, tail)) = name.split_once('_') else { return name.to_string() };
    let same = |who: Option<&str>| who.is_some_and(|w| w.eq_ignore_ascii_case(head));
    if (same(maker) || same(author)) && !tail.trim().is_empty() { tail.trim().to_string() } else { name.to_string() }
}

/// One row of the answer, or none when the row is not a usable model.
fn row(model: &Value, first: bool, memory: u64, free: u64) -> Option<Value> {
    let repo = model.get("id").and_then(Value::as_str).filter(|r| local_entry::is_repo_name(r))?;
    let gated = matches!(model.get("gated"), Some(Value::String(_)) | Some(Value::Bool(true)));
    let params = model_facts::params(model);
    // A model in parts: the count Hugging Face gives covers one part, so no size is guessed.
    let parts = hub_answer::only_parts(model);
    let too_big = !parts && params.is_some_and(|p| !mac_limits::fits_memory(fit_guess::bytes_of(p), memory));
    let no_room = !parts && !too_big && params.is_some_and(|p| !fit_guess::fits(fit_guess::bytes_of(p), memory, free));
    if first {
        let name = repo.to_ascii_lowercase();
        if gated || parts || too_big || no_room || LEFT_OUT.iter().any(|w| name.contains(w)) || params.is_none_or(|p| p < ONE_BILLION) { return None; }
    }
    let facts = model_facts::facts(model);
    let shown = without_maker_prefix(&display_name(repo), facts.get("maker").and_then(Value::as_str), facts.get("author").and_then(Value::as_str));
    let mut out = json!({ "repo": repo, "name": shown, "too_big": too_big, "no_room": no_room, "parts": parts, "gated": gated, "tested": TESTED.contains(&repo) });
    for key in ["maker", "author", "since"] { if let Some(v) = facts.get(key) { out[key] = v.clone(); } }
    if let (Some(p), false) = (params, parts) { out["size"] = json!(fit_guess::about_text(p)); }
    Some(out)
}

/// The one line printed: the rows of the answer in Hugging Face's order.
pub fn list_line(answer: &Value, words: &str, memory: u64, free: u64) -> String {
    let first = words.is_empty();
    let rows: Vec<Value> = answer.as_array().map(|a| a.iter().filter_map(|m| row(m, first, memory, free)).take(if first { FIRST_MAX } else { FOUND_MAX }).collect()).unwrap_or_default();
    json!({ "ok": true, "query": words, "models": rows }).to_string()
}

pub async fn run(opts: &Options, words: Option<&str>) -> Result<String, Fail> {
    let words = clean(words.unwrap_or(""), WORDS_MAX);
    let (memory, free) = mac_limits::read(opts)?;
    let hub = Hub::new(opts)?;
    let path = if words.is_empty() { LIST.to_string() } else { format!("{LIST}&search={}", url::form_urlencoded::byte_serialize(words.as_bytes()).collect::<String>()) };
    let answer = tokio::time::timeout(limit(opts), hub.json(&path)).await.map_err(|_| Fail::new("slow", "Hugging Face did not answer in time"))??;
    Ok(list_line(&answer, &words, memory, free))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_read_plainly_and_the_first_list_drops_what_it_should() {
        assert_eq!(display_name("unsloth/Qwen3-4B-GGUF"), "Qwen3 4B");
        assert_eq!(display_name("x/Phi-4-mini-instruct-gguf"), "Phi-4 mini instruct");
        let m = |id: &str, n: u64| json!({ "id": id, "author": "a", "gguf": { "total": n }, "tags": [] });
        let answer = json!([m("a/Big-GGUF", 70_000_000_000u64), m("a/Tiny-GGUF", 500_000_000u64), m("a/x-uncensored-GGUF", 4_000_000_000u64), m("a/Fine-GGUF", 4_000_000_000u64), m("bad name", 4_000_000_000u64)]);
        let first: Value = serde_json::from_str(&list_line(&answer, "", 16_000_000_000, 100_000_000_000)).unwrap();
        assert_eq!(first["models"].as_array().unwrap().len(), 1);
        let found: Value = serde_json::from_str(&list_line(&answer, "x", 16_000_000_000, 100_000_000_000)).unwrap();
        assert_eq!(found["models"].as_array().unwrap().len(), 4, "a search leaves nothing out");
        assert_eq!(found["models"][0]["too_big"], true);
    }

    #[test]
    fn a_model_in_parts_never_shows_the_size_of_one_part() {
        let f = |n: &str, b: u64| json!({ "rfilename": n, "size": b, "lfs": { "size": b, "sha256": "ab" } });
        let sibs = vec![
            f("Sub-L/N-IQ3_S-00001-of-00004.gguf", 47_718_550_176), f("Sub-L/N-IQ3_S-00004-of-00004.gguf", 13_338_053_216),
            f("Sub-M/N-Q4-00001-of-00002.gguf", 30_000_000_000), f("Sub-M/N-Q4-00002-of-00002.gguf", 800_000_000),
            f("extra/N-Draft-Q4_K_M.gguf", 687_590_912), f("vision/mmproj-N-F16.gguf", 1_128_046_944),
            f("vision/N-vocab.gguf", 9_426_880), json!({ "rfilename": "dir/N-direction.gguf", "size": 16_928 }),
        ];
        let model = json!({ "id": "a/Huge-GGUF", "gguf": { "total": 1_171_080_448u64 }, "siblings": sibs });
        let found: Value = serde_json::from_str(&list_line(&json!([model]), "x", 16_000_000_000, 100_000_000_000)).unwrap();
        let row = &found["models"][0];
        assert_eq!((row["parts"].clone(), row.get("size").is_none(), row["too_big"].clone()), (json!(true), true, json!(false)));
        // A model whose own name holds "-of-" is not taken for parts, and shows its size.
        let named = json!({ "id": "a/Mix-GGUF", "gguf": { "total": 4_000_000_000u64 }, "siblings": [f("mix-of-experts-Q4.gguf", 2_000_000_000)] });
        let found: Value = serde_json::from_str(&list_line(&json!([named]), "x", 16_000_000_000, 100_000_000_000)).unwrap();
        assert_eq!((found["models"][0]["parts"].clone(), found["models"][0]["size"].is_string()), (json!(false), true));
    }

    #[test]
    fn a_row_carries_a_checked_upload_date() {
        let at = |created: Value| {
            let mut m = json!({ "id": "a/Fine-GGUF", "author": "a", "gguf": { "total": 4_000_000_000u64 }, "tags": [] });
            if !created.is_null() { m["createdAt"] = created; }
            let found: Value = serde_json::from_str(&list_line(&json!([m]), "x", 16_000_000_000, 100_000_000_000)).unwrap();
            found["models"][0].get("since").cloned()
        };
        assert_eq!(at(json!("2025-04-29T10:00:00.000Z")), Some(json!("2025-04-29")), "the day of createdAt, from the list answer");
        assert_eq!(at(json!("2024-02-29T00:00:00Z")), Some(json!("2024-02-29")), "a leap day is a day");
        for bad in [json!("soon"), json!(""), json!(20250429), json!("2025-13-01"), json!("2025-02-30"), json!("2023-02-29"), json!("2025-00-10"), json!("2025-04-00"), json!("<script>alert(1)</script>"), json!("<b>2025-04-29</b>"), json!("2025/04/29"), json!("2025-4-29x"), Value::Null] {
            assert_eq!(at(bad.clone()), None, "{bad} is not a date, so the row has none");
        }
    }

    #[test]
    fn parts_get_no_size_no_room_is_its_own_cause_and_a_maker_prefix_goes() {
        assert_eq!(without_maker_prefix("LiquidAI_LFM2.5 1.2B", Some("LiquidAI"), None), "LFM2.5 1.2B");
        assert_eq!(without_maker_prefix("Akahsizrr_voltron 1.1 mini", None, Some("akahsizrr")), "voltron 1.1 mini");
        assert_eq!(without_maker_prefix("Other_thing", Some("Qwen"), None), "Other_thing");
        let split = json!({ "id": "a/Huge-GGUF", "gguf": { "total": 321_000_000_000u64 }, "siblings": [{ "rfilename": "m-00001-of-00003.gguf" }, { "rfilename": "m-00002-of-00003.gguf" }] });
        let plain = json!({ "id": "a/Fine-GGUF", "gguf": { "total": 4_000_000_000u64 }, "siblings": [{ "rfilename": "m.gguf" }] });
        let first: Value = serde_json::from_str(&list_line(&json!([split.clone(), plain.clone()]), "", 16_000_000_000, 100_000_000_000)).unwrap();
        assert_eq!(first["models"].as_array().unwrap().len(), 1, "a model in parts stays out of the first list");
        let found: Value = serde_json::from_str(&list_line(&json!([split, plain.clone()]), "x", 16_000_000_000, 100_000_000_000)).unwrap();
        assert_eq!((found["models"][0]["parts"].clone(), found["models"][0].get("size").is_none()), (json!(true), true));
        let tight: Value = serde_json::from_str(&list_line(&json!([plain]), "x", 16_000_000_000, 3_000_000_000)).unwrap();
        assert_eq!((tight["models"][0]["too_big"].clone(), tight["models"][0]["no_room"].clone()), (json!(false), json!(true)));
    }
}
