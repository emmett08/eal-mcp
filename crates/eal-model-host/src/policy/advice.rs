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
    value
        .as_array()?
        .iter()
        .map(|v| v.as_str().filter(|s| !s.trim().is_empty()))
        .collect()
}

fn conditions(value: &Value) -> Option<BTreeSet<BTreeSet<&str>>> {
    value.as_array()?.iter().map(ids).collect()
}

/// The server sorts and deduplicates the groups and their members.
pub(crate) fn matches_request(args: &Value, report: &Value, identity: &Value) -> bool {
    let empty = json!([]);
    if let Some(limit) = args["max_suggestions"].as_u64() {
        let Some(items) = report["suggestions"].as_array() else {
            return false;
        };
        // The native response budget may reduce this prefix further.
        if items.len() as u64 > limit {
            return false;
        }
    }
    report["assessment_id"] == args["assessment_id"]
        && report["claim"] == args["claim"]
        && ids(args.get("required_evidence").unwrap_or(&empty))
            .is_some_and(|set| ids(&report["required_evidence"]) == Some(set))
        && conditions(args.get("necessary_conditions").unwrap_or(&empty))
            .is_some_and(|set| conditions(&report["necessary_conditions"]) == Some(set))
        && identity.as_object().is_some_and(|fields| {
            fields
                .iter()
                .all(|(key, value)| report.get(key) == Some(value))
        })
}

pub(crate) fn invalid() -> Value {
    json!({"tool":TOOL, "is_error":true,
        "error":"Revision advice has an invalid format or does not match the request. Inspect the native response."})
}

fn text(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.trim().is_empty())
}

// Validate the whole envelope before reducing it for the model. A bad row
// beyond the prompt budget still invalidates the reply retained for handover.
fn valid_item(item: &Value, groups: usize, unmet: &[usize]) -> bool {
    let facts = &item["observed"];
    if let Some(index) = facts.get("condition_index") {
        let Some(i) = index.as_u64().and_then(|n| usize::try_from(n).ok()) else {
            return false;
        };
        let any_met = unmet.binary_search(&i).is_err();
        if i >= groups || facts.get("any_met").is_some_and(|v| *v != any_met) {
            return false;
        }
    }
    ["rule", "finding", "action", "verify"]
        .iter()
        .all(|k| text(&item[*k]))
        && matches!(
            item["basis"].as_str(),
            Some("structural" | "observed" | "question")
        )
        && text(&item["target"]["kind"])
        && text(&item["target"]["id"])
        && item["priority"].as_u64().is_some()
        && item["observed"].is_object()
}

fn valid_identity(report: &Value) -> bool {
    [
        "assessment_id",
        "claim",
        "assessed_at",
        "source_digest",
        "context_fingerprint",
        "method_registry_fingerprint",
    ]
    .iter()
    .all(|k| text(&report[*k]))
        && matches!(
            report["claim_status"].as_str(),
            Some("supported" | "contested" | "unsupported" | "out_of_scope")
        )
        && report
            .get("collection_id")
            .is_some_and(|v| v.is_null() || text(v))
}

fn unmet_conditions(report: &Value) -> Option<(usize, Vec<usize>)> {
    let inventory = ids(&report["required_evidence"])?;
    if !matches!(
        (inventory.is_empty(), report["evidence_coverage"].as_str()),
        (true, Some("no_inventory")) | (false, Some("open" | "covered"))
    ) {
        return None;
    }
    let groups = conditions(&report["necessary_conditions"])?;
    // condition_index refers to the normalised report order.
    if report["necessary_conditions"] != json!(groups) {
        return None;
    }
    let outcomes = report["condition_results"].as_object()?;
    let expected: BTreeSet<_> = groups.iter().flatten().copied().collect();
    if outcomes.len() != expected.len()
        || expected.iter().any(|id| {
            !matches!(
                outcomes.get(*id).and_then(Value::as_str),
                Some("met" | "not_met" | "unresolved")
            )
        })
    {
        return None;
    }
    let mut unmet = Vec::new();
    for (index, group) in groups.iter().enumerate() {
        if group.is_empty() {
            return None;
        }
        if !group.iter().any(|id| outcomes[*id] == "met") {
            unmet.push(index);
        }
    }
    if report
        .get("unmet_condition_indices")
        .is_some_and(|v| *v != json!(unmet))
    {
        return None;
    }
    Some((groups.len(), unmet))
}

// Leave room for collection_relation, which depends on the current host state.
const VIEW_BYTES: usize = 3000 - 64;

pub(crate) fn collection_relation(report: &Value, state: &HostState) -> &'static str {
    match state.get("collection_id") {
        Some(id) if id.is_string() && report["collection_id"] == *id => "same_as_task",
        Some(id) if id.is_string() => "different_from_task",
        _ => "no_task_collection",
    }
}

pub(super) fn summary(report: &Value) -> Value {
    let (Some(items), Some(limits)) = (
        report["suggestions"].as_array(),
        report["analysis_limits"].as_array(),
    ) else {
        return invalid();
    };
    let Some((groups, unmet)) = unmet_conditions(report) else {
        return invalid();
    };
    if !valid_identity(report)
        || !items.iter().all(|item| valid_item(item, groups, &unmet))
        || !limits.iter().all(text)
        || report.get("independent_checks").is_some_and(|checks| {
            checks
                .as_array()
                .is_none_or(|items| !items.iter().all(text))
        })
        || report["schema"] != "EAL/revision-advice/1"
        || report["advisory_only"] != true
        || !report["assessment_complete"].is_boolean()
        || report["analysis_complete"] != limits.is_empty()
        || (report["analysis_complete"] == true && report["assessment_complete"] != true)
        || !report["suggestions_complete"].is_boolean()
        || report["omitted_suggestions"].as_u64().is_none()
        || report
            .get("report_budget_limited")
            .is_some_and(|v| !v.is_boolean() || (*v == true && report["omitted_suggestions"] == 0))
        || report["suggestions_complete"]
            != (report["analysis_complete"] == true && report["omitted_suggestions"] == 0)
    {
        return invalid();
    }
    let mut view = json!({
        "tool":TOOL, "is_error":false, "result_available":true, "advisory_only":true,
        "assessment_complete":report["assessment_complete"],
        "analysis_complete":report["analysis_complete"], "analysis_limit_count":limits.len(),
        "report_suggestions_complete":report["suggestions_complete"],
        "report_omitted_suggestions":report["omitted_suggestions"],
        "caller_conditions":groups,
        "unmet_condition_count":unmet.len(),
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
    if let Some(limited) = report.get("report_budget_limited") {
        view["report_budget_limited"] = limited.clone();
    }
    if small(&report["collection_id"]) {
        view["collection_id"] = report["collection_id"].clone();
    } else {
        view["collection_id_omitted"] = json!(true);
    }
    if let Some(first) = limits.first().filter(|v| v.is_string() && small(v)) {
        view["first_analysis_limit"] = first.clone();
    }
    // Keep a prefix in priority order. Never cut a name, a qualification or
    // the verification test mid-sentence. Other detail stays in the trace.
    for (index, item) in items.iter().enumerate() {
        let mut row = json!({});
        for key in ["rule", "priority", "basis", "finding", "action", "verify"] {
            row[key] = item[key].clone();
        }
        for key in ["kind", "id"] {
            row["target"][key] = item["target"][key].clone();
        }
        // Keep the native rule's diagnostic references, including inputs
        // distinguishing two routes and the upstream cause of an open check.
        // Never splice a prefix into an identifier or import unrelated fields.
        row["observed"] = observed(&item["observed"]);
        let mut candidate = view.clone();
        candidate["suggestions"].as_array_mut().unwrap().push(row);
        candidate["model_omitted_suggestions"] = json!(items.len() - index - 1);
        if candidate.to_string().len() > VIEW_BYTES {
            candidate["suggestions"][index]["observed"] = json!({"details_omitted":true});
            if candidate.to_string().len() > VIEW_BYTES {
                break;
            }
        }
        view = candidate;
    }
    // After specific findings, use remaining space for the independent
    // questions. These matter especially when no applicable rule fired.
    for key in [
        "unmet_condition_indices",
        "necessary_conditions",
        "condition_results",
        "independent_checks",
    ] {
        if let Some(value) = report.get(key) {
            let mut candidate = view.clone();
            candidate[key] = value.clone();
            if candidate.to_string().len() <= VIEW_BYTES {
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
