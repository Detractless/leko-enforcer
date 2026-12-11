//! The one-line JSON requests the worker reads. The custom website rule modes and the rule
//! text key are read under the old and the new name, so a daemon on either build is understood.

use serde::Deserialize;

use crate::website_speed::custom_rules::CustomRuleSpec;

#[derive(Debug, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum CliRequest {
    Choice {
        state: String,
        instructions: String,
        options: Vec<(String, String)>,
    },
    BatchChoice {
        items: Vec<ChoiceItem>,
    },
    Noul {
        state: String,
        instructions: String,
        true_label: Option<String>,
        false_label: Option<String>,
    },
    PassK {
        text: String,
        #[serde(default = "default_gate")]
        gate: String,
        #[serde(default)]
        question: String,
    },
    Website {
        text: String,
        /// Pack ids whose trees to run (`nsfw`, `streaming`). Left out means both.
        #[serde(default)]
        trees: Option<Vec<String>>,
    },
    #[serde(alias = "custom_website_rule")]
    CustomRule {
        text: String,
        #[serde(alias = "custom_website_rule")]
        rule: String,
        #[serde(default)]
        threshold: Option<f64>,
    },
    #[serde(alias = "custom_website_rules")]
    CustomRules {
        text: String,
        #[serde(default, alias = "custom_website_rules")]
        rules: Vec<CustomRuleSpec>,
        #[serde(default)]
        packs: Vec<String>,
    },
}

#[derive(Debug, Deserialize)]
pub struct ChoiceItem {
    pub state: String,
    pub instructions: String,
    pub options: Vec<(String, String)>,
}

fn default_gate() -> String {
    "tier1_outcome".to_string()
}
