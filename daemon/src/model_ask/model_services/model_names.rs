//! Reading what a service sends back: the model names of a list, the answer text of a reply, and
//! the names that are close to one the user typed. Pure code, no web calls.

use serde_json::Value;

/// Names of an OpenAI style list: `data[].id`. Google lists them as "models/<name>".
pub fn openai_names(body: &[u8]) -> Option<Vec<String>> {
    let doc: Value = serde_json::from_slice(body).ok()?;
    let rows = doc.get("data")?.as_array()?;
    Some(rows.iter().filter_map(|r| r.get("id").and_then(Value::as_str)).map(|id| id.strip_prefix("models/").unwrap_or(id).to_string()).collect())
}

/// Names of one page of an Anthropic list and the cursor of the next page, when there is one.
pub fn anthropic_page(body: &[u8]) -> Option<(Vec<String>, Option<String>)> {
    let doc: Value = serde_json::from_slice(body).ok()?;
    let names = doc.get("data")?.as_array()?.iter().filter_map(|r| r.get("id").and_then(Value::as_str)).map(str::to_string).collect();
    let more = doc.get("has_more").and_then(Value::as_bool).unwrap_or(false);
    let last = doc.get("last_id").and_then(Value::as_str).map(str::to_string);
    Some((names, if more { last } else { None }))
}

/// The text of `choices[0].message.content`, a string or a list of text parts.
pub fn openai_answer(body: &[u8]) -> Option<String> {
    let doc: Value = serde_json::from_slice(body).ok()?;
    let content = doc.get("choices")?.as_array()?.first()?.get("message")?.get("content")?;
    let text = match content {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts.iter().filter_map(|p| p.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join(""),
        _ => return None,
    };
    Some(text.trim().to_string())
}

/// The text blocks of an Anthropic reply, joined.
pub fn anthropic_answer(body: &[u8]) -> Option<String> {
    let doc: Value = serde_json::from_slice(body).ok()?;
    let parts = doc.get("content")?.as_array()?;
    let text: Vec<&str> = parts.iter().filter(|p| p.get("type").and_then(Value::as_str) == Some("text")).filter_map(|p| p.get("text").and_then(Value::as_str)).collect();
    Some(text.join("").trim().to_string())
}

fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let up = row[j + 1];
            row[j + 1] = (diag + usize::from(ca != cb)).min(up + 1).min(row[j] + 1);
            diag = up;
        }
    }
    row[b.len()]
}

/// Up to three names that look like the typed one: one holds the other, or few letters differ.
pub fn close_names(typed: &str, all: &[String]) -> Vec<String> {
    let want = typed.trim().to_lowercase();
    let reach = (want.chars().count() / 3).max(3);
    let mut scored: Vec<(usize, &String)> = all
        .iter()
        .filter_map(|name| {
            let low = name.to_lowercase();
            let d = distance(&want, &low);
            let holds = !want.is_empty() && (low.contains(&want) || want.contains(&low));
            if holds { Some((low.len().abs_diff(want.len()).min(d), name)) } else if d <= reach { Some((d + 1, name)) } else { None }
        })
        .collect();
    scored.sort();
    scored.dedup_by(|a, b| a.1 == b.1);
    scored.into_iter().take(3).map(|(_, n)| n.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_and_answers_are_read_in_each_shape() {
        let google = br#"{"data":[{"id":"models/gemini-2.0-flash"},{"id":"gemini-pro"}]}"#;
        assert_eq!(openai_names(google).unwrap(), vec!["gemini-2.0-flash", "gemini-pro"]);
        assert_eq!(anthropic_page(br#"{"data":[{"id":"a"}],"has_more":true,"last_id":"a"}"#).unwrap(), (vec!["a".to_string()], Some("a".to_string())));
        assert_eq!(anthropic_page(br#"{"data":[{"id":"b"}],"has_more":false,"last_id":"b"}"#).unwrap().1, None);
        assert_eq!(openai_answer(br#"{"choices":[{"message":{"content":" hi "}}]}"#).unwrap(), "hi");
        assert_eq!(openai_answer(br#"{"choices":[{"message":{"content":[{"type":"text","text":"a"},{"text":"b"}]}}]}"#).unwrap(), "ab");
        assert_eq!(anthropic_answer(br#"{"content":[{"type":"thinking","thinking":"x"},{"type":"text","text":"yes"}]}"#).unwrap(), "yes");
        assert!(openai_answer(b"<html>").is_none() && openai_names(b"{}").is_none() && anthropic_answer(b"[]").is_none());
    }

    #[test]
    fn close_names_offer_at_most_three_of_the_nearest() {
        let all: Vec<String> = ["gpt-4o", "gpt-4o-mini", "gpt-4.1", "gpt-4.1-mini", "text-embedding-3-small", "whisper-1"].iter().map(|s| s.to_string()).collect();
        let near = close_names("gpt-4p", &all);
        assert_eq!(near.first().map(String::as_str), Some("gpt-4o"));
        assert!(near.len() <= 3 && !near.contains(&"whisper-1".to_string()));
        assert_eq!(close_names("GPT-4O", &all)[0], "gpt-4o");
        assert!(close_names("zzzzzzzzzz", &all).is_empty());
        assert!(close_names("", &all).is_empty());
    }
}
