//! What a model's show call asks for, checked: the rules table, the card of one rule by its id, or
//! the usage card of a period. The keys come from the model's tool call; nothing here runs.

use serde_json::{Map, Value};

use crate::dialog::usage_answers::period_words::{self, Period};

/// The periods a model may name, as the tool list spells them.
const PERIODS: [&str; 5] = ["today", "yesterday", "this_week", "last_7_days", "this_month"];

/// One checked show call.
#[derive(Debug, Clone, PartialEq)]
pub enum Shown {
    Rules,
    Rule(String),
    Usage(Period),
}

impl Shown {
    /// Reads `what` (rules, rule or usage) with the rule id or the period it needs. A usage show
    /// with no period is today. Anything else is an error, and the whole reply is then unusable.
    pub fn read(keys: &Map<String, Value>) -> Result<Shown, String> {
        match keys.get("what").and_then(Value::as_str) {
            Some("rules") => Ok(Shown::Rules),
            Some("rule") => {
                let id = keys.get("rule").and_then(Value::as_str).map(str::trim).unwrap_or_default();
                let plain = !id.is_empty() && id.chars().count() <= 80 && !id.chars().any(char::is_control);
                plain.then(|| Shown::Rule(id.to_string())).ok_or_else(|| "rule must be the id of a rule".to_string())
            }
            Some("usage") => match keys.get("period") {
                None => Ok(Shown::Usage(Period::Today)),
                Some(Value::String(name)) if PERIODS.contains(&name.as_str()) => Ok(Shown::Usage(period_words::read(&name.replace('_', " ")))),
                Some(_) => Err("the period is not known".to_string()),
            },
            _ => Err("what must be rules, rule or usage".to_string()),
        }
    }

    /// The rule the call is about, when it names one.
    pub fn rule_id(&self) -> Option<&str> {
        match self {
            Shown::Rule(id) => Some(id),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(value: Value) -> Result<Shown, String> {
        Shown::read(value.as_object().unwrap())
    }

    #[test]
    fn the_three_shows_and_their_periods_are_read() {
        assert_eq!(read(json!({"what": "rules"})), Ok(Shown::Rules));
        assert_eq!(read(json!({"what": "rule", "rule": " yt "})), Ok(Shown::Rule("yt".into())));
        assert_eq!(read(json!({"what": "usage"})), Ok(Shown::Usage(Period::Today)));
        assert_eq!(read(json!({"what": "usage", "period": "last_7_days"})), Ok(Shown::Usage(Period::Last7)));
        assert_eq!(read(json!({"what": "usage", "period": "this_week"})), Ok(Shown::Usage(Period::ThisWeek)));
        assert_eq!(read(json!({"what": "usage", "period": "this_month"})), Ok(Shown::Usage(Period::ThisMonth)));
    }

    #[test]
    fn anything_else_is_refused() {
        assert!(read(json!({"what": "table"})).is_err());
        assert!(read(json!({"what": "rule"})).is_err());
        assert!(read(json!({"what": "usage", "period": "last year"})).is_err());
        assert!(read(json!({})).is_err());
    }
}
