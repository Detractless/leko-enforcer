//! One rule as Maeve sees it in a turn: what it blocks, when, whether it is sealed right now,
//! any active pass and any running countdown unlock. Built from the cached files on every
//! read, so the time-dependent parts are always for the turn's own moment.

use chrono::{DateTime, Duration, TimeZone, Utc};
use leko_core::domain::seal_eval::{countdown_state, countdown_wait, is_restart, CountdownState};
use leko_core::domain::{allow_edit, gather_passive, is_time_active, pass_active, ChangeDirection, EditDecision, PassState, ProofNow, ProposedEdit};
use leko_core::models::{pack_id_of, policy_pack, Pass, PassLength, Seal, Target, TimeBasedSchedule};
use leko_core::store::proof_state::ProofState;
use leko_core::TechnologyManagementRule;

use crate::dialog::spec;
use crate::dialog::spec::spec_wording::clock_words::clock_with_day;
use crate::dialog::spec::spec_wording::counts::{say_counted, wait_minutes};

#[derive(Debug, Clone, PartialEq)]
pub struct RuleView {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// "websites", "apps", "pack", "custom", "allow_only_apps", "allow_only_websites" or "device".
    pub kind: &'static str,
    /// Whole sites, such as `youtube.com`.
    pub sites: Vec<String>,
    /// Site sections, such as `youtube.com/shorts`.
    pub sections: Vec<String>,
    /// App bundle ids.
    pub apps: Vec<String>,
    pub pack: Option<String>,
    pub custom: Option<String>,
    /// "always", "one_time", "routine" or "pomodoro".
    pub schedule_kind: &'static str,
    pub ends_at: Option<DateTime<Utc>>,
    pub active_now: bool,
    /// "no seal", "countdown seal", "restart seal", "active schedule seal" and so on.
    pub seal_kind: &'static str,
    /// True when turning the rule off is refused right now.
    pub sealed_now: bool,
    pub pass_ends: Option<DateTime<Utc>>,
    pub unlock_left_secs: Option<u64>,
    pub rule: TechnologyManagementRule,
}

pub fn seal_kind(seal: &Seal) -> &'static str {
    match seal {
        Seal::NoSeal => "no seal",
        Seal::CountdownSeal { .. } => "countdown seal",
        Seal::QueuedDelaySeal { .. } => "delay seal",
        Seal::TypingSeal { .. } => "typing seal",
        Seal::TaskSeal { .. } => "task seal",
        Seal::EditWindowSeal { .. } => "edit window seal",
        Seal::ActiveScheduleSeal { .. } => "active schedule seal",
        Seal::PartnerPasswordSeal { .. } => "partner password seal",
        Seal::RestartSeal => "restart seal",
        Seal::CustomVerifier { .. } => "verifier seal",
    }
}

/// "a countdown seal" or "an active schedule seal".
pub fn with_article(kind: &str) -> String {
    let article = if kind.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
    format!("{article} {kind}")
}

fn parse(text: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text).ok().map(|t| t.with_timezone(&Utc))
}

fn pass_end(rule: &TechnologyManagementRule, state: &PassState, now: &ProofNow) -> Option<DateTime<Utc>> {
    if !pass_active(&rule.pass, state, &now.moment) {
        return None;
    }
    let Pass::EarnPass { length, .. } = &rule.pass else { return None };
    let earned = parse(state.earned_at.as_deref()?)?;
    match length {
        PassLength::TimedPass { minutes } => Some(earned + Duration::minutes(i64::from(*minutes))),
        PassLength::RestOfDayPass => {
            let local = earned.with_timezone(&now.moment.zone);
            let midnight = (local.date_naive() + Duration::days(1)).and_hms_opt(0, 0, 0)?;
            now.moment.zone.from_local_datetime(&midnight).earliest().map(|t| t.with_timezone(&Utc))
        }
    }
}

pub fn view(rule: &TechnologyManagementRule, proof: &ProofState, pass: &PassState, now: &ProofNow) -> RuleView {
    let (mut sites, mut apps, mut pack, mut custom) = (Vec::new(), Vec::new(), None, None);
    let kind = match &rule.target {
        Target::SpecificWebsites { sites: list } => {
            sites = list.iter().map(|s| s.trim().to_lowercase()).collect();
            "websites"
        }
        Target::SpecificApps { apps: list } => {
            apps = list.clone();
            "apps"
        }
        Target::TopicDetectedWebsites { .. } => {
            pack = pack_id_of(&rule.target).map(str::to_string);
            "pack"
        }
        Target::CustomWebsiteRule { text, .. } => {
            custom = Some(text.clone());
            "custom"
        }
        Target::AllowOnlyApps { .. } => "allow_only_apps",
        Target::AllowOnlyWebsites { .. } => "allow_only_websites",
        Target::WholeDevice { .. } => "device",
    };
    let sections: Vec<String> = sites.iter().filter(|s| s.contains('/')).cloned().collect();
    sites.retain(|s| !s.contains('/'));
    let (schedule_kind, ends_at) = match &rule.schedule.time_based {
        TimeBasedSchedule::AlwaysOnSchedule => ("always", None),
        TimeBasedSchedule::OneTimeSchedule { end_at, .. } => ("one_time", parse(end_at)),
        TimeBasedSchedule::RoutineSchedule { .. } => ("routine", None),
        TimeBasedSchedule::PomodoroSchedule { .. } => ("pomodoro", None),
    };
    let seal_proof = gather_passive(&rule.id, &rule.seal, proof, now);
    let pause = ProposedEdit { field: "enabled".to_string(), direction: ChangeDirection::Pause };
    let sealed_now = rule.seal != Seal::NoSeal && allow_edit(rule, &pause, &now.moment, &seal_proof) != EditDecision::Allowed;
    let unlock_left_secs = countdown_wait(&rule.seal).and_then(|wait| {
        match countdown_state(proof.unseal_requests.get(&rule.id), wait, now) {
            CountdownState::Waiting { remaining_seconds } => Some(remaining_seconds),
            _ => None,
        }
    });
    RuleView {
        id: rule.id.clone(),
        name: rule.name.clone(),
        enabled: rule.enabled,
        kind,
        sites,
        sections,
        apps,
        pack,
        custom,
        schedule_kind,
        ends_at,
        active_now: is_time_active(&rule.schedule.time_based, &now.moment),
        seal_kind: seal_kind(&rule.seal),
        sealed_now,
        pass_ends: pass_end(rule, pass, now),
        unlock_left_secs,
        rule: rule.clone(),
    }
}

/// A clock time in the turn's zone, such as "3:42 PM".
pub fn clock_time(at: DateTime<Utc>, now: &ProofNow) -> String {
    clock_with_day(at, now)
}

/// How Maeve names a pack rule: its spoken pack name.
pub fn pack_words(id: &str) -> String {
    policy_pack(id).map_or_else(|| id.replace('_', " "), |p| p.spoken.to_string())
}

/// The one sentence that tells the user how to unlock a sealed rule.
pub fn unlock_step(view: &RuleView, now: &ProofNow) -> String {
    let name = &view.name;
    let minutes = |secs: u64| wait_minutes(secs).to_string();
    if let Some(left) = view.unlock_left_secs {
        return say_counted("unlock.step_running", wait_minutes(left), &[("n", &minutes(left))]);
    }
    match &view.rule.seal {
        Seal::CountdownSeal { wait_seconds, .. } => {
            say_counted("unlock.step_countdown", wait_minutes(*wait_seconds), &[("rule", name), ("n", &minutes(*wait_seconds))])
        }
        seal if is_restart(seal) => spec::say("unlock.step_restart", &[("rule", name)]),
        Seal::ActiveScheduleSeal { buffer_minutes } => match view.ends_at {
            Some(end) => {
                let time = clock_time(end + Duration::minutes(i64::from(*buffer_minutes)), now);
                spec::say("unlock.step_schedule_time", &[("time", &time)])
            }
            None => spec::say("unlock.step_schedule_end", &[]),
        },
        Seal::QueuedDelaySeal { delay_seconds, .. } => say_counted("unlock.step_delay", wait_minutes(*delay_seconds), &[("n", &minutes(*delay_seconds))]),
        _ => spec::say("unlock.step_fallback", &[]),
    }
}
