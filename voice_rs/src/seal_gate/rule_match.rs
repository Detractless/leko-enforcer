//! Whole-word keyword matching, and finding the rules a spoken sentence names.

use leko_core::TechnologyManagementRule;
use serde_json::Value;

/// The words of a sentence, lowercased. Dots and dashes stay inside a word so a site such as
/// `reddit.com` is one word; a dot, dash or quote at either end is dropped.
pub fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '-' || c == '\''))
        .map(|word| word.trim_matches(|c: char| c == '.' || c == '-' || c == '\''))
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// True when a keyword appears as whole words, in order, so "credit" never counts as "edit".
pub fn has_any(said: &[String], keywords: &[&str]) -> bool {
    keywords.iter().any(|keyword| {
        let parts = words(keyword);
        !parts.is_empty() && said.windows(parts.len()).any(|window| window == parts.as_slice())
    })
}

/// The positions of the rules a sentence names: by the spoken site (one of the rule's sites or
/// apps, a subdomain counts, or a word of its name), or by the rule's whole name said in order.
/// A sentence that names no rule gets none, never a fallback to the first rule.
pub fn named_rules(rules: &[TechnologyManagementRule], said: &[String], site: Option<&str>) -> Vec<usize> {
    rules
        .iter()
        .enumerate()
        .filter(|(_, rule)| site.is_some_and(|site| names_site(rule, site)) || has_any(said, &[rule.name.as_str()]))
        .map(|(index, _)| index)
        .collect()
}

/// One saved rule as the pick reader sees it: its whole name in plain words, and the single
/// words that point at it (a site, an app, a Topic or a telling word of its name).
#[derive(Debug, Clone)]
pub struct PickRule {
    pub id: String,
    pub on: bool,
    pub name: Vec<String>,
    pub keys: Vec<String>,
}

/// What this chat has in view: the list last shown, the rules picked last, the rule touched last.
/// All three are dropped when the context timer runs out or the chat is closed, and pointing
/// words ("them", "both", "it", "the first one") mean only these, never the saved order.
pub struct PickMemory<'a> {
    pub shown: &'a [String],
    pub picked: &'a [String],
    pub last: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    /// Not a sentence about saved rules: a word fits no rule, no pick word and no filler.
    Nothing,
    /// The rules meant, in saved order, the rules an "except" left out, whether only names picked
    /// them, and what the pick was based on: `named`, `all`, `list_shown` or `just_changed`.
    Rules { ids: Vec<String>, minus: Vec<String>, by_name: bool, basis: &'static str },
    /// The pick fits nothing the user has: the key of the sentence that says so.
    Unclear(&'static str),
}

const FILLER: &[&str] = &[
    "the", "a", "an", "my", "your", "of", "one", "ones", "rule", "rules", "please", "now", "right", "just", "and", "also", "back",
    "again", "com", "too", "so", "then", "okay", "ok", "hey", "well", "thanks", "all", "every", "each", "everything", "both", "them",
    "those", "these", "it", "that", "this", "other", "others", "rest", "remaining", "else",
];
const ORDINALS: &[&str] = &["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"];
const COUNTS: &[&str] = &["two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];

fn count(word: &str) -> Option<usize> {
    if word == "both" {
        return Some(2);
    }
    COUNTS.iter().position(|w| *w == word).map(|at| at + 2).or_else(|| word.parse().ok().filter(|n| *n > 0))
}

fn ordinal(word: &str) -> Option<usize> {
    let digits = || ["st", "nd", "rd", "th"].iter().find_map(|end| word.strip_suffix(end)?.parse().ok());
    ORDINALS.iter().position(|w| *w == word).map(|at| at + 1).or_else(digits).or((word == "top").then_some(1))
}

/// True for a word the pick reader gives its own meaning, so it never stands for one rule.
pub fn pick_word(word: &str) -> bool {
    let joins = ["last", "bottom", "number", "except", "besides", "excluding", "but", "apart", "from", "than", "not", "for", "on", "off"];
    FILLER.contains(&word) || joins.contains(&word) || ordinal(word).is_some() || count(word).is_some()
}

type Found = Result<Option<(Vec<String>, &'static str)>, &'static str>;

/// The rules one run of words means and what the pick was based on. Ok(None) when a word is
/// unknown or nothing picks a rule; Err when a pointing word has nothing in view to point at.
fn resolve(words: &[String], rules: &[PickRule], memory: &PickMemory) -> Found {
    let mut used = vec![false; words.len()];
    let mut ids: Vec<String> = Vec::new();
    let has = |word: &str| words.iter().any(|w| w == word);
    // Whole names first, longest first, so "Block Reddit" wins over the single word "reddit".
    let mut by_length: Vec<&PickRule> = rules.iter().filter(|rule| !rule.name.is_empty()).collect();
    by_length.sort_by_key(|rule| std::cmp::Reverse(rule.name.len()));
    for rule in by_length {
        let n = rule.name.len();
        let at = (0..(words.len() + 1).saturating_sub(n)).find(|at| words[*at..*at + n] == rule.name[..] && !used[*at..*at + n].contains(&true));
        if let Some(at) = at {
            used[at..at + n].fill(true);
            ids.push(rule.id.clone());
        }
    }
    for (at, word) in words.iter().enumerate() {
        let keyed: Vec<&PickRule> = rules.iter().filter(|rule| !used[at] && rule.keys.contains(word)).collect();
        used[at] |= !keyed.is_empty();
        ids.extend(keyed.iter().map(|rule| rule.id.clone()));
    }
    let by_name = !ids.is_empty();
    // Places follow the list this chat showed. With none in view they are asked about.
    let base = memory.shown;
    let (mut placed, mut blind) = (false, false);
    let mut wanted = None;
    for at in 0..words.len() {
        if used[at] {
            continue;
        }
        let word = words[at].as_str();
        let next = words.get(at + 1).filter(|_| !used.get(at + 1).copied().unwrap_or(true)).and_then(|w| count(w));
        let from_end = matches!(word, "last" | "bottom");
        let picked: Option<Vec<usize>> = match (ordinal(word), from_end, next) {
            (Some(1), _, Some(n)) => Some((0..n).collect()),
            (None, true, Some(n)) => Some((0..n).map(|back| base.len().wrapping_sub(back + 1)).collect()),
            (Some(place), _, _) => Some(vec![place - 1]),
            (None, true, _) => Some(vec![base.len().wrapping_sub(1)]),
            _ if matches!(word, "number" | "rule") => next.map(|n| vec![n - 1]),
            _ => None,
        };
        if let Some(places) = picked {
            if base.is_empty() {
                blind = true;
            } else if places.iter().any(|place| *place >= base.len()) {
                return Err("switch.no_position");
            } else {
                ids.extend(places.iter().map(|place| base[*place].clone()));
            }
            used[at] = true;
            let took_next = next.is_some() && (ordinal(word) == Some(1) || from_end || matches!(word, "number" | "rule"));
            if took_next {
                used[at + 1] = true;
            }
            placed = true;
        } else if let Some(n) = count(word) {
            // Typed text arrives with "one" written as "1"; alone it is filler ("the other 1").
            wanted = (n > 1).then_some(n).or(wanted);
            used[at] = true;
        } else if !FILLER.contains(&word) {
            return Ok(None);
        }
    }
    if blind {
        return Err("switch.which_rules");
    }
    if by_name || placed {
        return Ok(Some((ids, if placed { "list_shown" } else { "named" })));
    }
    let all: Vec<String> = rules.iter().map(|rule| rule.id.clone()).collect();
    let last: Vec<String> = memory.last.map(str::to_string).into_iter().collect();
    let any = |list: &[&str]| list.iter().any(|word| has(word));
    let says_all = any(&["all", "every", "each", "everything"]);
    let pointing = any(&["them", "those", "these"]);
    // What is in view. A pointing word that fits none of it is asked about, never guessed.
    let (picked, shown, touched) = ((memory.picked, "just_changed"), (memory.shown, "list_shown"), (&last[..], "just_changed"));
    let seen = |view: [(&[String], &'static str); 3], fits: &dyn Fn(&[String]) -> bool| {
        view.into_iter().find(|(set, _)| fits(set)).map(|(set, basis)| (set.to_vec(), basis)).ok_or("switch.which_rules")
    };
    let (found, basis) = if let Some(n) = wanted {
        // "Both my rules" and "all three" count the rules the user has. "Them both" must fit what is in view.
        if (has("rules") || says_all) && !pointing && all.len() == n {
            (all, "all")
        } else {
            seen([picked, shown, touched], &|set| set.len() == n)?
        }
    } else if any(&["other", "others", "rest", "remaining", "else"]) {
        let (known, _) = seen([picked, touched, touched], &|set| !set.is_empty())?;
        (all.iter().filter(|id| !known.contains(id)).cloned().collect(), "just_changed")
    } else if says_all || words.windows(2).any(|w| matches!(w[0].as_str(), "my" | "your" | "the") && w[1] == "rules") {
        (all, "all")
    } else if pointing {
        seen([picked, shown, touched], &|set| !set.is_empty())?
    } else if any(&["it", "that", "this"]) && !all.is_empty() {
        seen([picked, touched, shown], &|set| set.len() == 1)?
    } else {
        return Ok(None);
    };
    Ok((!found.is_empty() || says_all).then_some((found, basis)))
}

/// Which saved rules a command means, from the words left after its action. `state` keeps only
/// rules that are on (true) or off (false). It never guesses: a pick that fits nothing is `Unclear`.
pub fn pick(words: &[String], state: Option<bool>, rules: &[PickRule], memory: &PickMemory) -> Picked {
    let cut = (0..words.len()).find_map(|at| match (words[at].as_str(), words.get(at + 1).map(String::as_str)) {
        ("apart", Some("from")) | ("other", Some("than")) | ("except", Some("for")) | ("but", Some("not")) => Some((at, at + 2)),
        ("except" | "besides" | "excluding" | "but", _) => Some((at, at + 1)),
        _ => None,
    });
    let (main, rest) = cut.map_or((words, &words[words.len()..]), |(end, from)| (&words[..end], &words[from..]));
    let run = |part: &[String]| match resolve(part, rules, memory) {
        Ok(Some(found)) => Ok(found),
        Ok(None) => Err(Picked::Nothing),
        Err(key) => Err(Picked::Unclear(key)),
    };
    // "Everything except Reddit" and "the ones that are off" start from every rule.
    let bare = main.iter().all(|word| ["the", "a", "one", "ones", "rule", "rules", "my"].contains(&word.as_str()));
    let every = bare && (cut.is_some() || state.is_some());
    let first = if every { Ok((rules.iter().map(|rule| rule.id.clone()).collect(), "all")) } else { run(main) };
    let (mut ids, basis) = match first {
        Ok(found) => found,
        Err(other) => return other,
    };
    let minus = match cut.map(|_| run(rest)) {
        Some(Ok((left_out, _))) => left_out,
        Some(Err(other)) => return other,
        None => Vec::new(),
    };
    ids.retain(|id| !minus.contains(id) && rules.iter().any(|rule| &rule.id == id));
    if let Some(on) = state {
        ids.retain(|id| rules.iter().any(|rule| &rule.id == id && rule.on == on));
        if ids.is_empty() && !rules.is_empty() {
            return Picked::Unclear(if on { "switch.none_on" } else { "switch.none_off" });
        }
    }
    ids.sort_by_key(|id| rules.iter().position(|rule| &rule.id == id));
    ids.dedup();
    Picked::Rules { ids, minus, by_name: basis == "named" && cut.is_none() && state.is_none(), basis }
}

fn names_site(rule: &TechnologyManagementRule, site: &str) -> bool {
    if words(&rule.name).iter().any(|word| word == site) {
        return true;
    }
    let target = serde_json::to_value(&rule.target).unwrap_or(Value::Null);
    let subdomain = format!(".{site}");
    strings_in(&target).iter().any(|value| {
        let value = value.to_lowercase();
        value == site || value.ends_with(&subdomain)
    })
}

fn strings_in(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Array(items) => items.iter().flat_map(strings_in).collect(),
        Value::Object(map) => map
            .iter()
            .filter(|(key, _)| key.as_str() != "kind")
            .flat_map(|(_, inner)| strings_in(inner))
            .collect(),
        _ => Vec::new(),
    }
}
