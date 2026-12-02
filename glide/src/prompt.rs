use crate::types::{ChoiceRequest, DecisionConfig, DecisionError, NoulRequest};

pub const MAX_OPTIONS: usize = 255;
const BODY_TAIL: &str = "\n\nThink it through briefly, then answer with the option letter only.";
const CHAT_PRE: &str = "<|im_start|>user\n";
const CHAT_POST: &str = "<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\nAnswer: (";

/// Formats `quick-empty-think-medium-v1` prompts identically to stock GLiDE-0.4B.
#[derive(Debug, Clone)]
pub struct Prompter {
    codes: Vec<String>,
}

impl Prompter {
    /// Build a prompter from `decision_config.json` option codes (`A`..`JT`).
    pub fn from_config(config: &DecisionConfig) -> Result<Self, DecisionError> {
        if config.codes.is_empty() {
            return Err(DecisionError::CorruptModel(
                "decision_config.json has empty codes".to_string(),
            ));
        }
        Ok(Self {
            codes: config.codes.clone(),
        })
    }

    /// Build a prompter with the default 255 GLiDE option codes (`A`..`Z`, `AA`..`JT`).
    pub fn default_codes() -> Self {
        let mut codes = Vec::with_capacity(MAX_OPTIONS);
        for c in b'A'..=b'Z' {
            codes.push((c as char).to_string());
        }
        'outer: for first in b'A'..=b'Z' {
            for second in b'A'..=b'Z' {
                if codes.len() >= MAX_OPTIONS {
                    break 'outer;
                }
                codes.push(format!("{}{}", first as char, second as char));
            }
        }
        Self { codes }
    }

    /// Render the inner user body without chat wrapper tokens.
    pub fn render_body(
        &self,
        state_text: &str,
        instructions: &str,
        options: &[(String, String)],
    ) -> Result<String, DecisionError> {
        if options.is_empty() {
            return Err(DecisionError::InvalidInput(
                "options must not be empty".to_string(),
            ));
        }
        if options.len() > MAX_OPTIONS || options.len() > self.codes.len() {
            return Err(DecisionError::InvalidInput(format!(
                "option count {} exceeds maximum {}",
                options.len(),
                MAX_OPTIONS
            )));
        }
        let mut lines = Vec::with_capacity(options.len());
        for (code, (key, desc)) in self.codes.iter().zip(options.iter()) {
            let clean_desc = if desc.is_empty() { key.as_str() } else { desc.as_str() };
            if clean_desc == key {
                lines.push(format!("({code}) {key}"));
            } else {
                lines.push(format!("({code}) {key}: {clean_desc}"));
            }
        }
        let raw = format!(
            "Context:\n{state_text}\n\nQuestion: {instructions}\n\nOptions:\n{}",
            lines.join("\n")
        );
        Ok(format!("{}{}", raw.trim_end(), BODY_TAIL))
    }

    /// Render a full `choice` prompt ready for ModernBERT tokenization.
    pub fn format_choice(&self, req: &ChoiceRequest) -> Result<String, DecisionError> {
        let body = self.render_body(&req.state, &req.instructions, &req.options)?;
        Ok(format!("{CHAT_PRE}{body}{CHAT_POST}"))
    }

    /// Expand a `noul` request into `("true", Yes)` and `("false", No)` options and render.
    pub fn format_noul(&self, req: &NoulRequest) -> Result<(String, Vec<String>), DecisionError> {
        let t_desc = req
            .true_label
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("Yes")
            .to_string();
        let f_desc = req
            .false_label
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("No")
            .to_string();
        let options = vec![
            ("true".to_string(), t_desc),
            ("false".to_string(), f_desc),
        ];
        let body = self.render_body(&req.state, &req.instructions, &options)?;
        let keys = vec!["true".to_string(), "false".to_string()];
        Ok((format!("{CHAT_PRE}{body}{CHAT_POST}"), keys))
    }
}
