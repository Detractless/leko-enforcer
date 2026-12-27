//! The typed turn memory of one open thread and the actions it drives: the question Maeve is
//! waiting on, the block being built, the last rule this thread touched and its undo step.
//! Every reply restarts a 50 second timer; when it runs out the pending question and an unapplied
//! draft are dropped, and a late "yes" confirms nothing.

pub mod apply_rule;
pub mod confirm_steps;
pub mod setup_answers;
pub mod turn_clock;
pub mod turn_off;
pub mod turn_steps;
pub mod undo_step;

use leko_core::models::Seal;

use super::rule_draft::RuleDraft;
use super::block_sites::{say_site, say_sites};
use crate::times_and_lists::target_count::first_and_count;
use super::setup::{InstalledApp, LiveSetupSnapshot, RuleView};
use super::spec;
use super::slots::Span;
pub use undo_step::UndoStep;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SealDuration {
    Countdown,
    Delay,
}

/// The one question Maeve is waiting on.
#[derive(Debug, Clone, PartialEq)]
pub enum PendingQuestion {
    /// "Did you want to block YouTube?" after a turn off found no rule.
    OfferRule { sites: Vec<String> },
    /// "Want me to make one?" after a rule list found none.
    OfferStart,
    /// "The Discord app, the discord.com website, or both?"
    Clash { app: InstalledApp, site: String, span: Span },
    Seal { rule_id: String, seal: Seal },
    SelectSeal { rule_id: String, duration: Option<SealDuration> },
    Delete { rule_id: String },
    /// "Delete every rule without a seal: A and B?"
    DeleteAll { rule_ids: Vec<String> },
    /// "Want me to block YouTube and Reddit for an hour so you can focus?"
    FocusBlock { sites: Vec<String> },
    /// "Block Reddit is off. Want me to turn it on for an hour so you can focus?"
    TurnOnFor { rule_id: String },
    /// "Turn off Block YouTube and Block Reddit?" after a picked model asked to turn rules on or off.
    TurnRules { rule_ids: Vec<String>, on: bool },
}

impl PendingQuestion {
    /// The short words Stage 0 sees for the waiting question.
    pub fn summary(&self) -> String {
        match self {
            PendingQuestion::OfferRule { sites } => format!("an offer to block {}", say_sites(sites)),
            PendingQuestion::OfferStart => "an offer to make a first rule".to_string(),
            PendingQuestion::Clash { app, site, .. } => format!("block the {} app, the {site} website, or both", app.name),
            PendingQuestion::Seal { rule_id, .. } => format!("sealing rule {rule_id}"),
            PendingQuestion::SelectSeal { rule_id, .. } => format!("choosing a seal for rule {rule_id}"),
            PendingQuestion::Delete { rule_id } => format!("deleting rule {rule_id}"),
            PendingQuestion::DeleteAll { rule_ids } => format!("deleting rules {}", rule_ids.join(", ")),
            PendingQuestion::FocusBlock { sites } => format!("an offer to block {} for an hour", say_sites(sites)),
            PendingQuestion::TurnOnFor { rule_id } => format!("an offer to turn rule {rule_id} on for an hour"),
            PendingQuestion::TurnRules { rule_ids, on } => format!("turning rules {} {}", rule_ids.join(", "), if *on { "on" } else { "off" }),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DialogueFrame {
    pub pending_question: Option<PendingQuestion>,
    /// True while `pending_question` was asked for a change a picked model wanted: only the user's
    /// own answer to it is read by the app, any other message goes to the model.
    pub model_asked: bool,
    pub draft: Option<RuleDraft>,
    /// The rule this thread saved or changed last; follow ups go to it when no draft is open.
    pub last_rule_id: Option<String>,
    pub undo: Option<UndoStep>,
    /// Set when the timer dropped something, so a late yes gets the timed out reply.
    pub timed_out: bool,
    /// The question node the last reply left open, for the footer and for picks.
    pub open: Option<String>,
    /// The node the turn in progress asked; it becomes `open` when the turn speaks.
    pub next_open: Option<String>,
    /// How many times the open guided question was asked again after an answer that fit no option.
    pub misses: u8,
    /// The tab sites offered while `pick_site` is open.
    pub candidates: super::candidates::Candidates,
    /// The apps `ask_which_app` offers: the near equal matches of the typed name.
    pub which_apps: Vec<super::setup::InstalledApp>,
    /// The payload (`rule_form` or `rules_table`) the reply of this turn carries; cleared each turn.
    pub payload: Option<serde_json::Value>,
    /// Interactive edit mode: the rule being edited and the field the pill jumped to.
    pub edit: Option<EditMode>,
    /// The ids a `footer_targets` line carries, held for the turn that reads them.
    pub targets_in: Option<Vec<String>>,
    /// What "Continue" reopens after a term question.
    pub resume: Option<super::rule_edit::resume_chip::Resume>,
    /// The usage card payload held whole, so a view or scope pick switches it without a new read.
    pub usage: Option<serde_json::Value>,
    /// The rules of the rule list last shown, in that order, so "the first one" means something.
    pub shown_rule_ids: Vec<String>,
    /// The rules the last on, off or delete command picked, for "them" and "the others".
    pub last_picked: Vec<String>,
    /// The action waiting for a pick after "Which ones do you mean?".
    pub pick_asked: Option<super::block_step::RuleAct>,
    /// `pick_asked` of the turn before, so the wait lasts exactly one turn whoever answers it.
    pub pick_due: Option<super::block_step::RuleAct>,
    /// What this turn's pick of saved rules was based on, for the decision log: `named`, `all`,
    /// `list_shown`, `just_changed`, or `asked` when nothing fit and the rules were shown.
    pub pick_basis: Option<&'static str>,
    /// The numbered name the name question last offered, for its one button ("Use Rule 014").
    pub offered_name: Option<String>,
    /// True while the turn in progress is a tap or a typed card field: it is never sent to a model.
    pub from_footer: bool,
    /// The card of the reply before this turn, so a card that waits on can be shown again.
    pub shown_card: Option<serde_json::Value>,
    /// True while the turn in progress asked a question at a waiting form question or card: the
    /// usual help may answer it, and nothing in the turn changes a rule or what waits.
    pub asked_here: bool,
}

/// Interactive edit mode of one rule.
#[derive(Debug, Clone, PartialEq)]
pub struct EditMode {
    pub rule_id: String,
    /// The field a `jump_field` named; None while the user has not picked one.
    pub field: Option<String>,
    /// Changes picked on the edit card and not saved yet: (field, choice) in the order picked.
    pub staged: Vec<(String, String)>,
    /// True when the staged changes are a picked model's draft: "yes" saves and "no" cancels them.
    pub by_model: bool,
}

impl DialogueFrame {
    /// True when a question or a draft is open, which is when Stage 0 runs.
    pub fn is_open(&self) -> bool {
        self.pending_question.is_some() || self.draft.is_some()
    }

    /// A new turn starts: the last reply's payload is gone and a waiting pick becomes due.
    pub fn start_turn(&mut self) {
        self.shown_card = self.payload.take();
        self.asked_here = false;
        self.pick_due = self.pick_asked.take();
        self.pick_basis = None;
    }

    pub fn cancel_waiting(&mut self) {
        self.drop_waiting();
        self.timed_out = false;
    }

    /// The 50 second timer ran out: what waited is dropped, and nothing is in view any more, so
    /// "them", "it" and "the first one" point at no rule until a reply shows or changes one.
    pub fn expire(&mut self) {
        self.drop_waiting();
        self.shown_rule_ids.clear();
        self.last_picked.clear();
        self.last_rule_id = None;
    }

    fn drop_waiting(&mut self) {
        let dropped = self.pending_question.take().is_some();
        self.model_asked = false;
        self.open = None;
        self.next_open = None;
        self.misses = 0;
        self.candidates = Default::default();
        self.which_apps.clear();
        let unapplied = self.draft.as_ref().is_some_and(|d| !d.is_applied());
        if unapplied {
            self.draft = None;
        }
        self.timed_out = dropped || unapplied;
        self.edit = None;
        self.payload = None;
        self.targets_in = None;
        self.resume = None;
        self.usage = None;
        self.pick_asked = None;
    }

    /// Forgets everything that points at `id`, after that rule is deleted.
    pub fn forget_rule(&mut self, id: &str) {
        self.shown_rule_ids.retain(|shown| shown != id);
        self.last_picked.retain(|picked| picked != id);
        if self.last_rule_id.as_deref() == Some(id) {
            self.last_rule_id = None;
        }
        if self.draft.as_ref().is_some_and(|d| d.applied_rule_id.as_deref() == Some(id)) {
            self.draft = None;
        }
        if self.edit.as_ref().is_some_and(|mode| mode.rule_id == id) {
            self.edit = None;
        }
    }
}

/// "A", "A and B", "A, B and C".
pub fn joined(items: &[String]) -> String {
    match items.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, head)) => format!("{} and {last}", head.join(", ")),
    }
}

/// What a rule blocks, said the way the user would: "YouTube", "the Steam app".
pub fn rule_targets(view: &RuleView, snap: &LiveSetupSnapshot) -> String {
    let items = target_items(view, snap, false);
    if items.is_empty() { view.name.clone() } else { joined(&items) }
}

/// The same for a spoken question: the first thing and a count ("YouTube +20"). A model is never
/// given this; it gets `rule_targets`.
pub fn short_targets(view: &RuleView, snap: &LiveSetupSnapshot) -> String {
    let items = target_items(view, snap, true);
    if items.is_empty() { view.name.clone() } else { first_and_count(&items) }
}

/// Each thing a rule blocks. The websites are one item, or one each when `one_each`.
fn target_items(view: &RuleView, snap: &LiveSetupSnapshot, one_each: bool) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    let mut sites = view.sites.clone();
    sites.extend(view.sections.iter().cloned());
    if one_each {
        items.extend(sites.iter().map(|site| say_site(site)));
    } else if !sites.is_empty() {
        items.push(say_sites(&sites));
    }
    for id in &view.apps {
        let name = snap.apps.iter().find(|a| &a.bundle_id == id).map_or(id.as_str(), |a| a.name.as_str());
        items.push(spec::say("rules.phrase_app", &[("app", name)]));
    }
    if let Some(pack) = &view.pack {
        items.push(super::setup::rule_view::pack_words(pack));
    }
    if let Some(text) = &view.custom {
        items.push(spec::say("rules.phrase_custom", &[("topic", text)]));
    }
    items
}

/// The first letter in upper case, for a sentence that starts with a target.
pub fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().collect::<String>() + chars.as_str())
}
