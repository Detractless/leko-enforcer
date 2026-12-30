//! Drawn rules as the page sends them, for the tests in this folder.
// Each test program uses its own share of these.
#![allow(dead_code)]

use leko_canvas::rule_translation::Part;
use leko_core::app_catalog::InstalledApp;
use leko_core::domain::ProofNow;
use leko_core::Moment;
use serde_json::{json, Value};

pub fn part(kind: &str, fields: Value) -> Part {
    serde_json::from_value(json!({ "type": kind, "fields": fields, "holes": [], "label": format!("{kind} name"), "uid": "p1" })).unwrap()
}

pub fn head(name: &str) -> Part {
    part("leko_rule", json!({ "NAME": name, "ENABLED": "On" }))
}

pub fn sites(sites: &str) -> Part {
    part("leko_specific_sites", json!({ "SITES": sites }))
}

pub fn wait_seal(minutes: u32) -> Part {
    part("leko_countdown_seal", json!({ "WAIT_AMOUNT": minutes, "WAIT_UNIT": "Minutes" }))
}

/// A complete rule that force closes its target, with `extra` parts behind it.
pub fn closing(name: &str, target: Part, extra: Vec<Part>) -> Vec<Part> {
    let mut parts = vec![head(name), part("leko_manual", json!({})), target, part("leko_close", json!({}))];
    parts.extend(extra);
    parts
}

pub fn app(name: &str, id: &str) -> InstalledApp {
    InstalledApp {
        name: name.to_string(),
        file_name: name.to_string(),
        bundle_id: id.to_string(),
        path: format!("/Applications/{name}.app").into(),
        running: false,
    }
}

/// A Monday at noon in New York.
pub fn noon() -> ProofNow {
    let moment = Moment::parse("2027-01-04T17:00:00Z", chrono_tz::America::New_York).unwrap();
    ProofNow { moment, uptime_ms: 5_000_000, boot: "boot-1".to_string() }
}
