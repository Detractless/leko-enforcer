//! Reads the answers to the schedule questions (Schedule, Time-Based, Usage-Based, the kinds and
//! the values) one rung at a time, and applies the rule once a value is chosen. A tapped option
//! and a spoken or typed answer take the same path.

use leko_core::models::{Period, UsageLimit, Window};

use super::ladder::choose;
use super::value_parse;
use super::{ask, draft_of};
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::rule_draft::RuleDraft;
use crate::dialog::rule_form::shortcut;
use crate::dialog::slots::{denies_always, read_span, says_always, Span};
use crate::dialog::spec;

/// What the user chose.
enum Fill {
    Span(Span),
    /// A Pomodoro with its work minutes, break minutes and cycles.
    Pomodoro(u32, u32, u32),
    Routine(Vec<u32>, Window),
    Usage(UsageLimit),
    /// A kind was chosen: ask the question below it.
    Step(&'static str),
    /// A length that cannot be read: ask again.
    Unclear,
    /// A typed value that cannot be read: ask again with this reply key.
    Retry(&'static str),
    Nothing,
}

fn daily(minutes: u32) -> Fill {
    Fill::Usage(UsageLimit::TimeLimit { minutes, period: Period::Daily, sharing: Default::default() })
}

fn sessions(max_sessions: u32) -> Fill {
    Fill::Usage(UsageLimit::SessionLimit { max_sessions, period: Period::Daily })
}

/// The period a limit question asks about, from its node id.
fn period_of(node: &str) -> Period {
    match node {
        n if n.ends_with("_weekly") => Period::Weekly,
        n if n.ends_with("_monthly") => Period::Monthly,
        _ => Period::Daily,
    }
}

/// The most minutes a limit may allow in one `period`.
fn max_minutes(period: &Period) -> u32 {
    match period {
        Period::Daily => 24 * 60,
        Period::Weekly => 7 * 24 * 60,
        Period::Monthly => 31 * 24 * 60,
    }
}

fn nine_to_five(days: std::ops::RangeInclusive<u32>) -> Fill {
    Fill::Routine(days.collect(), Window { start_minute: 540, end_minute: 1020 })
}

fn of_rung(rung: &str) -> Fill {
    match rung {
        "time_based" => Fill::Step("ask_time_kind"),
        "usage_based" => Fill::Step("ask_usage_kind"),
        "one_time_schedule" => Fill::Step("ask_one_time_length"),
        "routine_schedule" => Fill::Step("ask_routine_hours"),
        "time_limit" => Fill::Step("ask_time_period"),
        "session_limit" => Fill::Step("ask_session_period"),
        "daily_time_limit" => Fill::Step("ask_time_limit"),
        "weekly_time_limit" => Fill::Step("ask_time_limit_weekly"),
        "monthly_time_limit" => Fill::Step("ask_time_limit_monthly"),
        "daily_session_limit" => Fill::Step("ask_session_limit"),
        "weekly_session_limit" => Fill::Step("ask_session_limit_weekly"),
        "monthly_session_limit" => Fill::Step("ask_session_limit_monthly"),
        "always_on_schedule" => Fill::Span(Span::AlwaysOn),
        "pomodoro_schedule" => Fill::Step("ask_pomodoro"),
        "pomodoro_classic" => Fill::Pomodoro(25, 5, 4),
        "pomodoro_long" => Fill::Pomodoro(50, 10, 3),
        "one_time_30_minutes" => Fill::Span(Span::Minutes(30)),
        "one_time_1_hour" => Fill::Span(Span::Minutes(60)),
        "one_time_2_hours" => Fill::Span(Span::Minutes(120)),
        "routine_weekdays_9_to_5" => nine_to_five(1..=5),
        "routine_every_day_9_to_5" => nine_to_five(1..=7),
        "time_limit_30_minutes" => daily(30),
        "time_limit_1_hour" => daily(60),
        "session_limit_3" => sessions(3),
        "session_limit_5" => sessions(5),
        _ => Fill::Nothing,
    }
}

/// What a typed or spoken value says when it names no rung.
fn typed(node: &str, input: &TurnIn) -> Fill {
    let amount = |value: Option<Fill>| value.unwrap_or(Fill::Retry("errors.ask_amount_again"));
    match node {
        "ask_routine_hours" => value_parse::routine(input.text)
            .map_or(Fill::Retry("errors.ask_routine_again"), |(days, window)| Fill::Routine(days, window)),
        "ask_time_limit" | "ask_time_limit_weekly" | "ask_time_limit_monthly" => amount(
            value_parse::minutes_up_to(input.text, max_minutes(&period_of(node)))
                .map(|minutes| Fill::Usage(UsageLimit::TimeLimit { minutes, period: period_of(node), sharing: Default::default() })),
        ),
        "ask_session_limit" | "ask_session_limit_weekly" | "ask_session_limit_monthly" => amount(
            value_parse::sessions(input.text).map(|max_sessions| Fill::Usage(UsageLimit::SessionLimit { max_sessions, period: period_of(node) })),
        ),
        "ask_pomodoro" => value_parse::pomodoro(input.text)
            .map_or(Fill::Retry("errors.ask_pomodoro_again"), |(work, rest, cycles)| Fill::Pomodoro(work, rest, cycles)),
        // Here a length was asked for, so one word ("forever") is enough for always on.
        "ask_schedule" | "ask_time_kind" | "ask_one_time_length" if says_always(input.text) => Fill::Span(Span::AlwaysOn),
        "ask_schedule" | "ask_time_kind" | "ask_one_time_length" => match (read_span(input.text, &input.now.moment), value_parse::routine(input.text)) {
            // Days with hours ("every weekday 9 to 5") are a routine at the two kind questions.
            (_, Some((days, window))) if node != "ask_one_time_length" => Fill::Routine(days, window),
            (Span::Absent, _) => Fill::Nothing,
            (Span::Unclear, _) => Fill::Unclear,
            (span, _) => Fill::Span(span),
        },
        _ => Fill::Nothing,
    }
}

/// Puts a chosen value in the draft; a new value replaces the one before it.
fn store(draft: &mut RuleDraft, fill: Fill) {
    (draft.pomodoro, draft.pomodoro_cycle, draft.routine, draft.usage) = (false, None, None, None);
    // A new limit asks the sharing question again.
    draft.sharing_asked = false;
    match fill {
        Fill::Span(span) => draft.set_span(span),
        Fill::Pomodoro(work, rest, cycles) => (draft.pomodoro, draft.pomodoro_cycle) = (true, Some((work, rest, cycles))),
        Fill::Routine(days, window) => draft.routine = Some((days, window)),
        Fill::Usage(limit) => draft.usage = Some(limit),
        _ => {}
    }
}

/// The answer to a schedule question, or None when the sentence is something else.
pub fn answer(frame: &mut DialogueFrame, node_id: &str, input: &TurnIn) -> Option<String> {
    let node = spec::node(node_id)?;
    // A name said with the schedule ("weekdays 9 to 5, call it Work") is read off first and kept.
    let extras = shortcut::read(input.text);
    let unnamed = shortcut::with_text(input, &extras.rest);
    let (input, name) = if extras.name.is_some() && extras.penalty.is_none() { (&unnamed, extras.name) } else { (input, None) };
    let fill = match choose(&node, node_id, input.text, 4) {
        // "not always" names the rung only to refuse it.
        Some(rung) if rung == "always_on_schedule" && denies_always(input.text) => Fill::Nothing,
        Some(rung) => of_rung(&rung),
        None => typed(node_id, input),
    };
    let fill = if matches!(fill, Fill::Nothing) { typed(node_id, input) } else { fill };
    match fill {
        Fill::Step(next) => {
            if let (Some(draft), true) = (frame.draft.as_mut(), name.is_some()) {
                draft.name = name;
            }
            return Some(ask(frame, next, &[]));
        }
        Fill::Unclear => {
            frame.next_open = Some(node_id.to_string());
            return Some(spec::say("errors.ask_length_again", &[]));
        }
        Fill::Retry(key) => {
            frame.next_open = Some(node_id.to_string());
            return Some(spec::say(key, &[]));
        }
        // The usual routing sees the words (a topic switch, a question).
        Fill::Nothing => return None,
        _ => {}
    }
    let mut draft = draft_of(frame);
    store(&mut draft, fill);
    if name.is_some() {
        draft.name = name;
    }
    frame.open = None;
    if !draft.has_target() {
        frame.draft = Some(draft);
        return Some(ask(frame, "pick_site", &[]));
    }
    Some(super::guided_finish::next(frame, draft, input))
}
