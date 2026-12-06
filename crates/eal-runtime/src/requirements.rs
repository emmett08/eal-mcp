//! Interpret predicate outcomes consistently in stored reviews and bounded packets.
use serde::Serialize;
use serde_json::{Map, Value};

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Requirements {
    Met,
    NotMet,
    Unresolved,
}

impl Requirements {
    /// Before comparability was recorded, only a successful comparison
    /// distinguished a result from a predicate that could not be evaluated.
    pub(crate) fn method_predicate(predicate: &Value) -> Self {
        match (predicate["holds"].as_bool(), predicate.get("comparable")) {
            (Some(true), None | Some(Value::Bool(true))) => Self::Met,
            (Some(false), Some(Value::Bool(true))) => Self::NotMet,
            _ => Self::Unresolved,
        }
    }

    pub(crate) fn classify(entry: &Map<String, Value>, issues_omitted: bool) -> Self {
        let issues = entry.get("availability_issues").and_then(Value::as_array);
        match entry.get("status").and_then(Value::as_str) {
            Some("available") if issues.is_none_or(Vec::is_empty) => Self::Met,
            Some("unavailable")
                if !issues_omitted
                    && issues.is_some_and(|items| {
                        !items.is_empty() && items.iter().all(|issue| issue == "predicate_not_met")
                    }) =>
            {
                Self::NotMet
            }
            _ => Self::Unresolved,
        }
    }
}
