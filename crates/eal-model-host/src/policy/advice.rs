//! Revision advice is a historical reading. Keep it outside the acquisition,
//! assessment and review state machines, including their retained identifiers.
use super::{HostState, Value, json, small};
use anyhow::{Result, bail};
use std::collections::BTreeSet;

pub(crate) const TOOL: &str = "eal_suggest_revisions";

pub(super) fn check_request(args: &Value, state: &HostState) -> Result<()> {
    // The general decoder already rejects changes to supplied state values.
    // Close omissions and prevent a model from inventing operator obligations.
    for key in ["source", "claim", "assessment_id"] {
        if !state.contains_key(key) || args[key].as_str().is_none_or(|s| s.trim().is_empty()) {
            bail!("Revision advice requires the task's {key}");
        }
    }
    for key in ["required_evidence", "necessary_conditions"] {
        let empty = json!([]);
        if state.get(key).unwrap_or(&empty) != args.get(key).unwrap_or(&empty) {
            bail!("For revision advice copy {key} from task state if present, otherwise omit it");
        }
    }
    if state.contains_key("max_suggestions") && args.get("max_suggestions").is_none() {
        bail!("Use the supplied max_suggestions");
    }
    Ok(())
}

fn ids(value: &Value) -> Option<BTreeSet<&str>> {
    value.as_array()?.iter().map(Value::as_str).collect()
}

fn conditions(value: &Value) -> Option<BTreeSet<BTreeSet<&str>>> {
    value.as_array()?.iter().map(ids).collect()
}

/// The server sorts and deduplicates the groups and their members.
pub(crate) fn matches_request(args: &Value, report: &Value, current: Option<&Value>) -> bool {
    let empty = json!([]);
    report["assessment_id"] == args["assessment_id"]
        && report["claim"] == args["claim"]
        && ids(args.get("required_evidence").unwrap_or(&empty))
            .is_some_and(|set| ids(&report["required_evidence"]) == Some(set))
        && conditions(args.get("necessary_conditions").unwrap_or(&empty))
            .is_some_and(|set| conditions(&report["necessary_conditions"]) == Some(set))
        && current.is_none_or(|identity| {
            identity
                .as_object()
                .is_some_and(|fields| fields.iter().all(|(key, value)| &report[key] == value))
        })
}

pub(crate) fn invalid() -> Value {
    json!({"tool":TOOL, "is_error":true,
        "error":"Revision advice has an invalid format or does not match the request. Inspect the native response."})
}

pub(super) fn summary(report: &Value) -> Value {
    let (Some(items), Some(limits)) = (
        report["suggestions"].as_array(),
        report["analysis_limits"].as_array(),
    ) else {
        return invalid();
    };
    if report["schema"] != "EAL/revision-advice/1"
        || report["advisory_only"] != true
        || !report["assessment_complete"].is_boolean()
        || report["analysis_complete"] != limits.is_empty()
        || (report["analysis_complete"] == true && report["assessment_complete"] != true)
        || !report["suggestions_complete"].is_boolean()
        || report["omitted_suggestions"].as_u64().is_none()
        || report["suggestions_complete"]
            != (report["analysis_complete"] == true && report["omitted_suggestions"] == 0)
    {
        return invalid();
    }
    let mut view = json!({
        "tool":TOOL, "is_error":false, "result_available":true, "advisory_only":true,
        "assessment_complete":report["assessment_complete"],
        "analysis_complete":report["analysis_complete"],
        "report_suggestions_complete":report["suggestions_complete"],
        "report_omitted_suggestions":report["omitted_suggestions"],
        "caller_conditions":report["necessary_conditions"].as_array().map(Vec::len),
        "details_omitted":true, "operator_full_report":"run.calls[].response.structuredContent",
        "suggestions":[], "model_omitted_suggestions":items.len()
    });
    for key in [
        "assessment_id",
        "claim",
        "claim_status",
        "assessed_at",
        "evidence_coverage",
    ] {
        if let Some(value) = report.get(key).filter(|v| v.is_string() && small(v)) {
            view[key] = value.clone();
        }
    }
    if let Some(first) = limits.first().filter(|v| v.is_string() && small(v)) {
        view["first_analysis_limit"] = first.clone();
    }
    // Keep a prefix in priority order. Never cut a name, a qualification or
    // the verification test mid-sentence. Other detail stays in the trace.
    for (index, item) in items.iter().enumerate() {
        let mut row = json!({});
        for key in ["rule", "basis", "finding", "action", "verify"] {
            let Some(value) = item[key].as_str() else {
                return invalid();
            };
            row[key] = json!(value);
        }
        for key in ["kind", "id"] {
            let Some(value) = item["target"][key].as_str() else {
                return invalid();
            };
            row["target"][key] = json!(value);
        }
        // Keep the native rule's diagnostic references, including inputs
        // distinguishing two routes and the upstream cause of an open check.
        // Never splice a prefix into an identifier or import unrelated fields.
        row["observed"] = observed(&item["observed"]);
        let mut candidate = view.clone();
        candidate["suggestions"].as_array_mut().unwrap().push(row);
        candidate["model_omitted_suggestions"] = json!(items.len() - index - 1);
        if candidate.to_string().len() > 3000 {
            candidate["suggestions"][index]["observed"] = json!({"details_omitted":true});
            if candidate.to_string().len() > 3000 {
                break;
            }
        }
        view = candidate;
    }
    // After specific findings, use remaining space for the independent
    // questions. These matter especially when no applicable rule fired.
    for key in ["condition_results", "independent_checks"] {
        if let Some(value) = report.get(key) {
            let mut candidate = view.clone();
            candidate[key] = value.clone();
            if candidate.to_string().len() <= 3000 {
                view = candidate;
            }
        }
    }
    view
}

fn observed(facts: &Value) -> Value {
    let mut result = json!({});
    for key in [
        "condition_index",
        "any_met",
        "alternatives",
        "alternatives_omitted",
        "witness_arguments",
        "witness_omitted",
        "argument_status",
        "target_status",
        "claim",
        "reasoning",
        "stronger_argument",
        "weaker_status",
        "stronger_status",
        "omitted_inputs",
        "omitted_input_count",
        "status",
        "target_kind",
        "target",
        "example_gap",
        "time_status",
        "validation",
        "requirements",
        "issues",
        "tool",
        "required_provenance_missing",
        "review_verdict",
        "predicate_failures",
        "predicate_failures_omitted",
        "depends_on",
        "check_fields",
        "check_fields_omitted",
        "method_issue",
        "method_status",
        "first_failed_index",
        "first_unresolved_index",
        "binding_holds",
        "verification_status",
    ] {
        let Some(value) = facts.get(key).filter(|v| !v.is_null()) else {
            continue;
        };
        let mut candidate = result.clone();
        candidate[key] = value.clone();
        if candidate.to_string().len() <= 768 {
            result = candidate;
        } else {
            result["details_omitted"] = json!(true);
            // Preserve a whole first witness when the complete list cannot fit.
            if let Some(first) = value
                .as_array()
                .and_then(|entries| entries.first())
                .filter(|v| small(v))
            {
                result[format!("first_{key}")] = first.clone();
            }
        }
    }
    result
}
