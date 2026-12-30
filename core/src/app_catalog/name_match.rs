//! Finds an app from a name that was said or typed. The scores, best first: an exact name or an
//! alias (1.0), a prefix (0.9), a whole word inside the name (0.86), then a close spelling by
//! edit distance, which must reach the floor of 0.8. Two apps within 0.05 of the best are a tie
//! that the caller asks about; a running app wins a tie it is alone in.
//!
//! Free sentences are stricter: only whole names and aliases count, and an app named by an
//! everyday word ("Home", "Notes") needs the word "app" in the sentence.

use super::aliases::Aliases;
use super::edit_distance::similarity;
use super::InstalledApp;

/// The lowest close spelling score that finds an app.
pub const FLOOR: f32 = 0.8;
/// Apps this close to the best score are a tie.
pub const TIE: f32 = 0.05;

/// The outcome of looking for one name.
#[derive(Debug, PartialEq)]
pub enum Found<'a> {
    Nothing,
    One(&'a InstalledApp),
    /// Near equal matches, A to Z: the caller asks which one.
    Which(Vec<&'a InstalledApp>),
}

/// Lower case, apostrophes dropped, every other mark a space, single spaces.
pub fn normalize(text: &str) -> String {
    let plain: String = text
        .to_lowercase()
        .chars()
        .filter(|c| *c != '\'' && *c != '\u{2019}')
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn compact(text: &str) -> String {
    text.replace(' ', "")
}

/// True when `needle` stands in `hay` as whole words (both already normalized).
fn says(hay: &str, needle: &str) -> bool {
    !needle.is_empty() && format!(" {hay} ").contains(&format!(" {needle} "))
}

/// True when `target` (an app name from the alias file) is this app.
fn is_app_named(target: &str, name: &str, file: &str) -> bool {
    target == name || target == file || name.strip_prefix(target).is_some_and(|rest| rest.starts_with(" in "))
}

/// How well the normalized `query` names `app`, from 0.0 (not at all) to 1.0.
pub fn score(query: &str, app: &InstalledApp, aliases: &Aliases) -> f32 {
    let (name, file) = (normalize(&app.name), normalize(&app.file_name));
    let q = compact(query);
    if q.is_empty() {
        return 0.0;
    }
    if [&name, &file].iter().any(|n| !n.is_empty() && compact(n) == q) {
        return 1.0;
    }
    if aliases.app_for(query).is_some_and(|target| is_app_named(target, &name, &file)) {
        return 1.0;
    }
    if q.chars().count() >= 3 {
        if name.starts_with(query) {
            return 0.9;
        }
        if says(&name, query) {
            return 0.86;
        }
    }
    if q.chars().count() < 4 {
        return 0.0;
    }
    let close = [&name, &file].iter().filter(|n| !n.is_empty()).map(|n| similarity(&q, &compact(n))).fold(0.0, f32::max);
    if close >= FLOOR {
        close.min(0.99)
    } else {
        0.0
    }
}

/// The app `query` names, a tie to ask about, or nothing. Never guesses below the floor.
pub fn find<'a>(query: &str, apps: &'a [InstalledApp]) -> Found<'a> {
    let aliases = Aliases::standard();
    let query = normalize(query);
    let scored: Vec<(f32, &InstalledApp)> = apps.iter().map(|app| (score(&query, app, aliases), app)).collect();
    let best = scored.iter().map(|(s, _)| *s).fold(0.0, f32::max);
    if best < FLOOR {
        return Found::Nothing;
    }
    let tied: Vec<&InstalledApp> = scored.iter().filter(|(s, _)| *s >= best - TIE).map(|(_, app)| *app).collect();
    if let [only] = tied.as_slice() {
        return Found::One(only);
    }
    let running: Vec<&&InstalledApp> = tied.iter().filter(|app| app.running).collect();
    if let [only] = running.as_slice() {
        return Found::One(only);
    }
    let mut tied = tied;
    tied.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Found::Which(tied)
}

/// Words that open an answer without naming an app.
const LEAD: &[&str] = &["block", "open", "the", "my", "a", "an", "please", "app", "apps", "application"];
/// Words that end the name in an answer ("Spotify for an hour").
const STOP: &[&str] = &["for", "until", "till", "during", "from", "starting", "right", "now"];
/// Words that may trail the name.
const TRAIL: &[&str] = &["app", "apps", "application", "please", "too"];

/// The name inside an answer to the app question: the lead words, the length part and the
/// trailing "app" left out.
pub fn answer_query(text: &str) -> String {
    let said = normalize(text);
    let mut words: Vec<&str> = said.split(' ').skip_while(|w| LEAD.contains(w)).collect();
    if let Some(end) = words.iter().position(|w| STOP.contains(w) || w.chars().all(|c| c.is_ascii_digit())) {
        words.truncate(end);
    }
    while words.last().is_some_and(|w| TRAIL.contains(w)) {
        words.pop();
    }
    words.join(" ")
}

/// The names a sentence puts next to the word "app": up to three words either side.
fn near_cue(words: &[&str]) -> Vec<String> {
    let mut names = Vec::new();
    for (i, _) in words.iter().enumerate().filter(|(_, w)| matches!(**w, "app" | "apps" | "application")) {
        for len in 1..=3usize.min(i) {
            names.push(answer_query(&words[i - len..i].join(" ")));
        }
        for len in 1..=3usize.min(words.len() - i - 1) {
            names.push(answer_query(&words[i + 1..i + 1 + len].join(" ")));
        }
    }
    names.retain(|n| !n.is_empty());
    names
}

/// The apps a free sentence names: whole names and aliases, with everyday names counted only when
/// the sentence says "app", and a close spelling right next to the word "app".
pub fn in_sentence(text: &str, apps: &[InstalledApp]) -> Vec<InstalledApp> {
    let aliases = Aliases::standard();
    let said = normalize(text);
    let words: Vec<&str> = said.split(' ').collect();
    let cue = words.iter().any(|w| matches!(*w, "app" | "apps" | "application"));
    let mut found: Vec<InstalledApp> = Vec::new();
    let mut add = |app: &InstalledApp| {
        if !found.iter().any(|f| f.path == app.path) {
            found.push(app.clone());
        }
    };
    for app in apps {
        let (name, file) = (normalize(&app.name), normalize(&app.file_name));
        if name.chars().count() < 3 || (aliases.needs_cue(&name) && !cue) {
            continue;
        }
        let by_alias = aliases.pairs().any(|(said_as, target)| says(&said, said_as) && is_app_named(target, &name, &file));
        // A one-word name heard as two or three words ("sketch pad" for Sketchpad). Only the
        // exact joined name counts, and only for names of 5 letters or more.
        let joined = compact(&name);
        let split = joined.chars().count() >= 5 && (2..=3).any(|n| words.windows(n).any(|run| run.concat() == joined));
        if says(&said, &name) || by_alias || split {
            add(app);
        }
    }
    if cue {
        for name in near_cue(&words) {
            if let Found::One(app) = find(&name, apps) {
                add(app);
            }
        }
    }
    found
}
