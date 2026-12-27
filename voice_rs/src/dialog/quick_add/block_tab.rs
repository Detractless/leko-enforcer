//! "Block this tab for an hour": one website rule for the front tab's site, saved in one turn with
//! the same schedule, name from its site and default penalty as any block. With no length the draft
//! is held and the schedule question opens. A second ask while the rule runs saves nothing.

use leko_core::models::{Target, TimeBasedSchedule};
use leko_core::Moment;

use crate::dialog::actions::apply_rule::apply;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::rule_draft::RuleDraft;
use crate::dialog::setup::rule_view::clock_time;
use crate::dialog::slots::{read_span, say_span, Span};
use crate::dialog::spec;
use crate::seal_gate::load_rules;

/// The end of a one-time block of `domain` that is running now, if there is one.
fn running_until(input: &TurnIn, domain: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    let store = load_rules(input.rules_path).ok()?;
    let now = input.now.moment.utc;
    store.rules.iter().filter(|rule| rule.enabled).find_map(|rule| {
        let Target::SpecificWebsites { sites } = &rule.target else { return None };
        let TimeBasedSchedule::OneTimeSchedule { start_at, end_at } = &rule.schedule.time_based else { return None };
        let zone = input.now.moment.zone;
        let (start, end) = (Moment::parse(start_at, zone).ok()?, Moment::parse(end_at, zone).ok()?);
        (sites.iter().any(|site| site == domain) && start.utc <= now && now < end.utc).then_some(end.utc)
    })
}

/// The reply to a block ask for `domain`; `rest` is the words after "this tab".
pub fn run(frame: &mut DialogueFrame, input: &TurnIn, rest: &str, domain: &str) -> String {
    if let Some(end) = running_until(input, domain) {
        return spec::say("quick_add.already_blocked", &[("domain", domain), ("time", &clock_time(end, &input.now))]);
    }
    let span = read_span(rest, &input.now.moment);
    let mut draft = RuleDraft { sites: vec![domain.to_string()], ..RuleDraft::default() };
    match span {
        Span::Unclear => return spec::say("errors.ask_length_again", &[]),
        Span::Absent => {
            let reply = crate::dialog::spec::dialogue_flow::ask(frame, "ask_schedule", &[("target", domain)]);
            frame.draft = Some(draft);
            return reply;
        }
        _ => draft.set_span(span),
    }
    let landed = apply(frame, draft, input.rules_path, &input.now);
    if frame.next_open.as_deref() != Some("rule_applied") {
        return landed;
    }
    frame.next_open = Some("quick_added".to_string());
    spec::say("rules.result_blocked", &[("targets", domain), ("span", &say_span(span, &input.now))])
}
