//! The changes a picked model may leave waiting on a rule's edit card besides the picks the card
//! offers: a new schedule (a length, or days and hours) and sites to add or take away. A waiting
//! change is kept as a (field, choice) pair; this file writes the choice, reads it back as an edit
//! and says it in words, so the card never shows a code.

use leko_core::domain::ProofNow;
use leko_core::models::Window;
use leko_core::TechnologyManagementRule as Rule;

use crate::dialog::block_sites::say_sites;
use crate::dialog::rule_edit::build_edit::build;
use crate::dialog::rule_edit::read_edit::Edit;
use crate::dialog::rule_form::payload;
use crate::dialog::slots::Span;
use crate::dialog::spoken_length::say_minutes;
use crate::times_and_lists::day_words::day_names;

/// The waiting field for sites to add, and for sites to take away.
pub const SITES_ADD: &str = "sites_add";
pub const SITES_REMOVE: &str = "sites_remove";

/// The choice of a schedule on certain days between two clock times.
pub fn routine_choice(days: &[u32], window: &Window) -> String {
    let days: Vec<String> = days.iter().map(u32::to_string).collect();
    format!("routine:{}:{}-{}", days.join(","), window.start_minute, window.end_minute)
}

/// The choice of a schedule that ends after some minutes from the save.
pub fn minutes_choice(minutes: u32) -> String {
    format!("minutes:{minutes}")
}

/// The edit a waiting schedule or sites choice stands for; None for any other field or a choice
/// that does not read.
pub fn read(field: &str, choice: &str) -> Option<Edit> {
    match field {
        "schedule" => {
            if let Some(minutes) = choice.strip_prefix("minutes:") {
                return Some(Edit::Span(Span::Minutes(minutes.parse().ok()?)));
            }
            let (days, hours) = choice.strip_prefix("routine:")?.split_once(':')?;
            let (start, end) = hours.split_once('-')?;
            let days = days.split(',').map(|day| day.parse().ok()).collect::<Option<Vec<u32>>>()?;
            Some(Edit::Routine(days, Window { start_minute: start.parse().ok()?, end_minute: end.parse().ok()? }))
        }
        SITES_ADD | SITES_REMOVE => {
            let sites: Vec<String> = choice.split(',').filter(|site| !site.is_empty()).map(str::to_string).collect();
            (!sites.is_empty()).then_some(Edit::Sites { sites, remove: field == SITES_REMOVE })
        }
        _ => None,
    }
}

/// The sites of a waiting sites choice as the user says them: "YouTube and reddit.com".
pub fn sites_said(choice: &str) -> String {
    say_sites(&choice.split(',').filter(|site| !site.is_empty()).map(str::to_string).collect::<Vec<_>>())
}

/// The waiting change in words that need no rule: "Add youtube.com", "Mon to Fri, 9:00 AM to 5:00 PM".
pub fn plain(field: &str, choice: &str) -> String {
    match read(field, choice) {
        Some(Edit::Sites { sites, remove }) => format!("{} {}", if remove { "Remove" } else { "Add" }, say_sites(&sites)),
        Some(Edit::Span(Span::Minutes(minutes))) => say_minutes(minutes),
        Some(Edit::Routine(days, window)) => format!("{}, {} to {}", day_names(&days), payload::clock(window.start_minute), payload::clock(window.end_minute)),
        _ => choice.to_string(),
    }
}

/// The words of a waiting change on `rule`: the schedule as the rule would have it after the change,
/// the sites added or taken away, or the new name.
pub fn words(rule: &Rule, field: &str, choice: &str, now: &ProofNow) -> String {
    match read(field, choice) {
        Some(Edit::Sites { .. }) | None => plain(field, choice),
        Some(edit) => build(rule, &edit, now).map_or_else(|| plain(field, choice), |change| payload::schedule_words(&change.new)),
    }
}

/// What the rule has now for a waiting field, to stand beside the waiting change.
pub fn has_now(rule: &Rule, field: &str) -> Option<String> {
    match field {
        "schedule" => Some(payload::schedule_words(rule)),
        SITES_ADD | SITES_REMOVE => Some(payload::target_words(&rule.target)),
        "name" => Some(rule.name.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_reads_back_as_the_edit_it_was_made_from() {
        let window = Window { start_minute: 540, end_minute: 1020 };
        assert_eq!(read("schedule", &routine_choice(&[1, 2, 3], &window)), Some(Edit::Routine(vec![1, 2, 3], window)));
        assert_eq!(read("schedule", &minutes_choice(45)), Some(Edit::Span(Span::Minutes(45))));
        assert_eq!(read(SITES_REMOVE, "a.com,b.com"), Some(Edit::Sites { sites: vec!["a.com".into(), "b.com".into()], remove: true }));
        assert_eq!(read("schedule", "routine:x"), None);
        assert_eq!(read("name", "Clips"), None);
    }
}
