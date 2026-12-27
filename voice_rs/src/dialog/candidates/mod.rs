//! The two tab candidates that "Which website should I block?" offers first: the active tab and
//! the most-used tab. They come from the daemon's page log (read only) and are worked out when the
//! question is asked, so a tap or a spoken "the active tab" answers it like a typed site.
//! Site lists, topic lists and list files share the parsers next to it.

pub mod front_app;
pub mod history_tail;
pub mod list_file;
pub mod site_list;
pub mod tab_pick;
pub mod topic_list;
pub mod upload_turn;

use std::path::Path;

use crate::dialog::actions::DialogueFrame;
use crate::dialog::setup::AppCatalog;
use crate::dialog::spec::{pick_option, Node};

/// The tab sites on offer; either may be missing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Candidates {
    pub active: Option<String>,
    pub most_used: Option<String>,
}

impl Candidates {
    /// Reads the log and the rules now. No browser in front, or a log that is missing or broken,
    /// gives no candidates.
    pub fn open(rules_path: &Path) -> Self {
        if !front_app::browser_in_front() {
            return Self::default();
        }
        let rows = history_tail::recent(&history_tail::log_path());
        tab_pick::choose(&rows, rules_path)
    }

    /// The domain of `source` ("active_tab" or "most_used_tab").
    pub fn domain_of(&self, source: &str) -> Option<&str> {
        match source {
            "active_tab" => self.active.as_deref(),
            "most_used_tab" => self.most_used.as_deref(),
            _ => None,
        }
    }

    /// The tab site `text` picks on `node`: the tapped or spoken tab option, or a typed or spoken
    /// site that is exactly one of the candidates.
    pub fn pick(&self, node: &Node, text: &str, named: &[String]) -> Option<String> {
        if let Some(domain) =
            pick_option(node, text).and_then(|option| option.source.as_deref()).and_then(|source| self.domain_of(source))
        {
            return Some(domain.to_string());
        }
        let offered = [self.active.as_deref(), self.most_used.as_deref()];
        named.iter().find(|site| offered.contains(&Some(site.as_str()))).cloned()
    }
}

/// A reply was spoken: `asked` is now the open question. Opening `pick_site` reads the tabs; any
/// other question drops them.
pub fn settle(frame: &mut DialogueFrame, asked: Option<String>, rules_path: &Path, apps: &AppCatalog) {
    frame.candidates = if asked.as_deref() == Some("pick_site") { Candidates::open(rules_path) } else { Candidates::default() };
    // A guided create still asking shows its form with only the answered fields chosen.
    if frame.payload.is_none() {
        if let (Some(node), Some(draft)) = (asked.as_deref(), frame.draft.as_ref().filter(|d| !d.is_applied())) {
            frame.payload = crate::dialog::rule_form::card_payloads::step_payload(draft, node, rules_path, &frame.candidates, apps);
        }
    } else if let Some(question) = asked.as_deref().filter(|node| ["offer_first_rule", "ask_pass_kind"].contains(node)) {
        // A card shown with one of these questions settles into what was asked, not what it listed.
        let asked_line = crate::dialog::rule_form::card_payloads::question_settle(question, false);
        if let (Some(card), Some(settle)) = (frame.payload.as_mut().and_then(|card| card.as_object_mut()), asked_line) {
            card.insert("settle".to_string(), settle);
        }
    }
    frame.open = asked;
}
