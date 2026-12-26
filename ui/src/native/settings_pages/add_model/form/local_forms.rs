//! The words of the two local forms: a Hugging Face name or link is read here, the look-up answer
//! becomes one confirm line, and the file or the confirmed model becomes the words for `add`.
//! Plain text work with no drawing and no network: the bar only reads what the helper program says.

use serde_json::{json, Value};

/// The words that ask the helper to look a model up (nothing is saved by it).
pub fn look_words(repo: &str) -> String { json!({ "look": repo }).to_string() }

/// The repo name inside a look-words payload, or none for any other payload.
pub fn looked_name(payload: &str) -> Option<String> {
    if !payload.starts_with("{\"look\":") { return None; }
    serde_json::from_str::<Value>(payload).ok()?.get("look")?.as_str().map(str::to_string)
}

fn part_ok(p: &str) -> bool {
    !p.is_empty() && p.len() <= 96 && p != "." && !p.contains("..") && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// `owner/name` from the same or from a https://huggingface.co/owner/name link (a page under it, a
/// query or a mark after it are dropped). Anything else, an http link, another site, a dataset or
/// a space, a path with a missing part, gives none.
pub fn parse_repo(text: &str) -> Option<String> {
    let text = text.trim();
    let (rest, link) = match text.strip_prefix("https://") {
        Some(r) => (r.strip_prefix("huggingface.co/")?, true),
        None => (text, false),
    };
    let rest = rest.split(['?', '#']).next()?;
    let parts: Vec<&str> = rest.trim_end_matches('/').split('/').collect();
    let (owner, name) = (*parts.first()?, *parts.get(1)?);
    let allowed = if link { true } else { parts.len() == 2 };
    let kind_page = matches!(owner, "datasets" | "spaces" | "docs" | "blog" | "api" | "huggingface.co");
    (allowed && !kind_page && part_ok(owner) && part_ok(name)).then(|| format!("{owner}/{name}"))
}

/// The confirm line and the words for `add` from a look-up answer: "Add Name, 1.9 GB". None when
/// the answer lacks a field, so a broken answer can never be confirmed.
pub fn confirm_of(found: &Value) -> Option<(String, String)> {
    let text = |k: &str| found.get(k).and_then(Value::as_str).filter(|t| !t.trim().is_empty()).map(str::to_string);
    let (name, size) = (text("name")?, text("size")?);
    let words = json!({
        "kind": "hub", "name": name, "repo": text("repo")?, "revision": text("revision")?, "file": text("file")?,
        "bytes": found.get("bytes")?.as_u64()?, "sha256": text("sha256")?,
    });
    Some((format!("Add {name}, {size}"), words.to_string()))
}

/// The words for `add` of a model file the user picked; it stays where it is.
pub fn file_words(path: &str) -> String { json!({ "kind": "file", "path": path }).to_string() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hugging_face_name_or_link_is_read_and_anything_else_is_refused() {
        let want = Some("ggml-org/SmolLM3-3B-GGUF".to_string());
        for ok in [
            "ggml-org/SmolLM3-3B-GGUF", "  ggml-org/SmolLM3-3B-GGUF\n", "ggml-org/SmolLM3-3B-GGUF/",
            "https://huggingface.co/ggml-org/SmolLM3-3B-GGUF", "https://huggingface.co/ggml-org/SmolLM3-3B-GGUF/",
            "https://huggingface.co/ggml-org/SmolLM3-3B-GGUF/tree/main", "https://huggingface.co/ggml-org/SmolLM3-3B-GGUF?show_file_info=a.gguf#files",
            "https://huggingface.co/ggml-org/SmolLM3-3B-GGUF/blob/main/SmolLM3-Q4_K_M.gguf",
        ] { assert_eq!(parse_repo(ok), want, "{ok}"); }
        for bad in [
            "", "   ", "model", "owner/", "/name", "a/b c", "a/b\u{7}", "a/../b", "a/..", "owner\\name", "-",
            "http://huggingface.co/ggml-org/SmolLM3-3B-GGUF", "https://example.com/ggml-org/SmolLM3-3B-GGUF",
            "https://huggingface.co.evil.com/a/b", "https://huggingface.co/", "https://huggingface.co/ggml-org",
            "https://huggingface.co/datasets/a/b", "https://huggingface.co/spaces/a/b", "huggingface.co/a/b",
            "ftp://huggingface.co/a/b", "a/b/c", "https://user@huggingface.co/a/b", "file:///etc/passwd", "$(id)/x",
        ] { assert_eq!(parse_repo(bad), None, "{bad:?}"); }
        // Only a name that was read goes out, in the look words, and comes back out of them.
        let words = look_words("ggml-org/SmolLM3-3B-GGUF");
        assert_eq!(looked_name(&words), want);
        assert_eq!(looked_name(&file_words("/data/a.gguf")), None);
    }

    #[test]
    fn a_path_with_quotes_or_signs_goes_to_the_helper_as_one_value() {
        use super::super::{form_fields::Way, form_state::{Form, Step}};
        for path in ["/data/it's \"a\" model; $(id) `id` | & > x.gguf", "/data/a b/\\n\u{e9}.gguf", "/data/{\"kind\":\"key\"}.gguf"] {
            // The words are JSON with the path as one string value, and nothing else.
            let v: Value = serde_json::from_str(&file_words(path)).unwrap();
            assert_eq!((v.as_object().map(|o| o.len()), v["kind"].as_str(), v["path"].as_str()), (Some(2), Some("file"), Some(path)));
            // The same through the form: what the helper reads is exactly what was typed.
            let mut f = Form::new(Way::File);
            f.tap(0);
            f.paste(path);
            let Step::Send(sent) = f.key(36, None, false) else { panic!("a path adds: {path}") };
            let v: Value = serde_json::from_str(&sent).unwrap();
            assert_eq!((v.as_object().map(|o| o.len()), v["kind"].as_str(), v["path"].as_str()), (Some(2), Some("file"), Some(path)), "{sent}");
        }
    }

    #[test]
    fn a_look_answer_becomes_a_confirm_line_and_the_add_words() {
        let found = json!({ "ok": true, "name": "SmolLM3-3B-GGUF", "repo": "ggml-org/SmolLM3-3B-GGUF", "revision": "89abcdef0123456789abcdef0123456789abcdef",
            "file": "SmolLM3-Q4_K_M.gguf", "bytes": 1915305312u64, "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef", "size": "1.9 GB" });
        let (line, words) = confirm_of(&found).unwrap();
        assert_eq!(line, "Add SmolLM3-3B-GGUF, 1.9 GB");
        let v: Value = serde_json::from_str(&words).unwrap();
        assert_eq!((v["kind"].as_str(), v["bytes"].as_u64(), v["file"].as_str()), (Some("hub"), Some(1915305312), Some("SmolLM3-Q4_K_M.gguf")));
        for key in ["name", "size", "repo", "revision", "file", "bytes", "sha256"] {
            let mut broken = found.clone();
            broken.as_object_mut().unwrap().remove(key);
            assert!(confirm_of(&broken).is_none(), "{key}");
        }
    }
}
