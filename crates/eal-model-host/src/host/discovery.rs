//! Authority for one operator-scoped investigation. Historical lookups can
//! use the last assessment ID, but only acquisition can select observations.
use crate::contract::HostState;
use anyhow::{Result, bail};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Discovery {
    collected_source: Option<Value>,
    pub(super) assessment: Option<Value>,
    pub(super) review_call: Option<usize>,
    pub(super) advice_call: Option<usize>,
    pub accepted: Option<Value>,
    pub review_feedback: Option<Value>,
    retry_remaining: bool,
    retry_identity: Option<String>,
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value[key].as_str().filter(|s| !s.trim().is_empty())
}

fn required(ids: &Value) -> Option<BTreeSet<&str>> {
    ids.as_array()?
        .iter()
        .map(|id| id.as_str().filter(|s| !s.trim().is_empty()))
        .collect()
}

pub(super) fn acquires(tool: &str) -> bool {
    matches!(tool, "eal_collect" | "eal_collect_claim" | "eal_execute")
}

impl Discovery {
    pub fn new(state: &HostState, retry_remaining: bool) -> Result<Self> {
        if !(state.get("source").is_some_and(Value::is_string)
            && state.get("context").is_some_and(Value::is_object)
            && state
                .get("claim")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.trim().is_empty())
            && state
                .get("required_evidence")
                .and_then(required)
                .is_some_and(|ids| !ids.is_empty()))
        {
            bail!(
                "discovery review requires task state with source, context, claim and non-empty required_evidence"
            );
        }
        Ok(Self {
            retry_remaining,
            ..Self::default()
        })
    }

    // Keep transmitted arguments intact. Null selects the omitted native
    // default and reordering a collection request does not authorise a repeat.
    pub fn normalise_call(tool: &str, args: &mut Value) {
        let fields = args.as_object_mut().expect("decoded argument object");
        fields.retain(|key, value| {
            !value.is_null() || !matches!(key.as_str(), "now" | "claim" | "evidence_ids")
        });
        if tool == "eal_collect"
            && let Some(ids) = fields.get_mut("evidence_ids").and_then(Value::as_array_mut)
        {
            ids.sort_by(|left, right| left.as_str().cmp(&right.as_str()));
        }
    }

    // decode_action already checks all supplied task-bound values. Here we
    // also prevent omission of optional arguments that would change identity.
    pub fn admission_error(&self, tool: &str, args: &Value, state: &HostState) -> Option<String> {
        if tool == crate::policy::advice::TOOL
            && self
                .assessment
                .as_ref()
                .is_none_or(|a| a["assessment_id"] != args["assessment_id"])
        {
            return Some("Obtain a current assessment before requesting revision advice".into());
        }
        if (acquires(tool) || tool == "eal_reason")
            && ["source", "context"]
                .iter()
                .any(|k| args.get(*k) != state.get(*k))
        {
            return Some("Use the supplied source and context".into());
        }
        if tool == "eal_execute" && args.get("claim") != state.get("claim") {
            return Some("Execute the supplied claim".into());
        }
        if matches!(tool, "eal_execute" | "eal_reason")
            && args.get("now").filter(|v| !v.is_null()) != state.get("now").filter(|v| !v.is_null())
        {
            return Some("Use the task assessment time, or omit now for current time".into());
        }
        if tool == "eal_reason"
            && (text(args, "collection_id").is_none()
                || args.get("collection_id") != state.get("collection_id"))
        {
            return Some(
                "Reason from the latest collection_id. Collect first if none is available".into(),
            );
        }
        None
    }

    // A model trained before the review tool existed may repeatedly propose
    // finish. Only the host's current assessment can trigger this read.
    pub fn awaiting_review(&self) -> bool {
        self.assessment
            .as_ref()
            .is_some_and(|a| a["assessment_complete"] == true)
            && self.review_feedback.is_none()
    }

    pub fn permits_repeat(&self, identity: &str) -> bool {
        self.retry_identity.as_deref() == Some(identity)
    }

    // Call after dispatch, including errors and uncertain transport. Admission
    // failures occur before dispatch and leave the investigation untouched.
    pub fn record(
        &mut self,
        tool: &str,
        identity: &str,
        result: Option<&Value>,
        state: &mut HostState,
    ) {
        let result = result.unwrap_or(&Value::Null);
        if acquires(tool) || tool == "eal_reason" {
            self.review_feedback = None;
            self.review_call = None;
            self.advice_call = None;
        }
        if acquires(tool) {
            self.assessment = None;
            self.accepted = None;
            self.collected_source = None;
            state.remove("collection_id");
            if self.permits_repeat(identity) {
                self.retry_remaining = false;
            }
            self.retry_identity = None;
            let collection = if tool == "eal_execute" {
                &result["collection"]
            } else {
                result
            };
            if text(collection, "collection_id").is_none()
                || text(collection, "source_digest").is_none()
                || collection["context"] != state["context"]
                || (tool == "eal_execute" && result["source_digest"] != collection["source_digest"])
            {
                return;
            }
            self.collected_source = Some(collection["source_digest"].clone());
            state.insert("collection_id".into(), collection["collection_id"].clone());
            if self.retry_remaining && access_failed(&collection["records"]) {
                self.retry_identity = Some(identity.to_owned());
            }
        }
        if matches!(tool, "eal_execute" | "eal_reason") {
            self.accepted = None;
            let assessment = if tool == "eal_execute" {
                &result["assessment"]
            } else {
                result
            };
            if let Some(id) = text(assessment, "assessment_id") {
                state.insert("assessment_id".into(), id.into());
            }
            self.assessment = self.identity(assessment, state);
        }
    }

    // The trusted native server computes canonical fingerprints and normalises
    // the task's submitted time. Compare the exact returned identities across
    // stages, including the assessment of an operator-supplied collection.
    fn identity(&self, assessment: &Value, state: &HostState) -> Option<Value> {
        if text(assessment, "collection_id").is_none()
            || assessment.get("collection_id") != state.get("collection_id")
            || self
                .collected_source
                .as_ref()
                .is_some_and(|digest| digest != &assessment["source_digest"])
        {
            return None;
        }
        Self::assessment_identity(assessment, state)
    }

    // Ordinary advice also checks the full identity when this run made the
    // assessment. In that mode the service can reason without a collection.
    pub(super) fn assessment_identity(assessment: &Value, state: &HostState) -> Option<Value> {
        if assessment["valid"] != true {
            return None;
        }
        let claim = state.get("claim")?.as_str()?;
        let mut identity = json!({
            "collection_id": assessment.get("collection_id")?,
            "claim":claim,
            "claim_status":text(&assessment["claims"][claim], "status")?,
            "assessment_complete":assessment["complete"].as_bool()?
        });
        for key in [
            "assessment_id",
            "source_digest",
            "context_fingerprint",
            "method_registry_fingerprint",
            "assessed_at",
        ] {
            identity[key] = text(assessment, key)?.into();
        }
        Some(identity)
    }

    pub fn record_review(
        &mut self,
        call_index: usize,
        args: &Value,
        result: Option<&Value>,
        state: &HostState,
        summary: &mut Value,
    ) {
        // Historical responses remain in the call trace. Keep their conclusions
        // out of the current investigation and its model-facing feedback.
        let Some(identity) = self
            .assessment
            .as_ref()
            .filter(|current| current["assessment_id"] == args["assessment_id"])
        else {
            *summary = json!({"tool":"eal_review_discovery","current_review":false,
                "assessment_id":args["assessment_id"],"finish_permitted":false,
                "operator_full_report":"run.calls[].response.structuredContent"});
            return;
        };
        self.accepted = None;
        self.review_call = None;
        if let Some(review) = result {
            if matches_assessment(identity, args, review, state) {
                self.review_call = Some(call_index);
                if review["assessment_complete"] == true && review["evidence_coverage"] == "covered"
                {
                    let mut accepted = identity.clone();
                    accepted["required_evidence"] = review["required_evidence"].clone();
                    self.accepted = Some(accepted);
                }
            } else {
                *summary = json!({"tool":"eal_review_discovery","is_error":true,
                    "error":"Review is inconsistent with the current assessment or its gap lists. Inspect the full response in the call trace."});
            }
        }
        summary["finish_permitted"] = json!(self.accepted.is_some());
        self.review_feedback = Some(summary.clone());
    }
}

fn matches_assessment(identity: &Value, args: &Value, review: &Value, state: &HostState) -> bool {
    if ["source", "claim", "required_evidence", "assessment_id"]
        .iter()
        .any(|k| args.get(*k) != state.get(*k))
        || review["schema"] != "EAL/discovery-review/1"
        || required(&review["required_evidence"]) != required(&state["required_evidence"])
        || identity
            .as_object()
            .is_none_or(|fields| fields.iter().any(|(k, v)| &review[k] != v))
    {
        return false;
    }
    let mut covered = true;
    for key in crate::policy::GAPS {
        let Some(gaps) = review[key].as_array() else {
            return false;
        };
        covered &= gaps.is_empty();
    }
    review["evidence_coverage"] == if covered { "covered" } else { "open" }
}

// A retained access failure is distinguishable from an uncertain dispatch,
// a measured negative, and an unresolved dependency in a pure derivation.
fn access_failed(records: &Value) -> bool {
    let Some(records) = records.as_object() else {
        return false;
    };
    let mut missing = false;
    for record in records.values() {
        if record["status"] == "ok" || record.get("tool").is_some_and(Value::is_null) {
            continue;
        }
        if text(record, "tool").is_none()
            || record["status"] != "error"
            || !matches!(
                record["error"]["type"].as_str(),
                Some("FileNotFoundError" | "PermissionError")
            )
        {
            return false;
        }
        missing = true;
    }
    missing
}
