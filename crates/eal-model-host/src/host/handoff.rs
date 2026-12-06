//! Build an operator handover from this run. This code has no session or
//! generator and cannot grant completion, dispatch a retry or change evidence.
mod gaps;

use super::{Discovery, HostState, discovery, policy};
use serde_json::{Value, json};

fn outline(task: &Value, state: &HostState, stop: &str) -> Value {
    let claim = state
        .get("claim")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty());
    let question = claim.map_or_else(
        || "Which claim and observations should this investigation cover?".into(),
        |id| format!("What does the evidence establish about {id}, and which checks remain open?"),
    );
    let request = task["request"].as_str();
    let mut out = json!({
        "operator_request":request.filter(|s| s.len() <= 2048),
        "request_omitted":request.is_some_and(|s| s.len() > 2048),
        "required_evidence":[], "required_evidence_omitted":0,
        "origin":"host", "stop":stop, "claim":claim, "question":question,
        "task_id":task.get("id"), "checks":[], "collection_id":Value::Null,
        "collection_origin":Value::Null, "collection_call":Value::Null, "records":[], "records_omitted":0,
        "acquisition_failures":[], "acquisition_failures_omitted":0,
        "assessment":Value::Null, "review_call":Value::Null, "findings":Value::Null,
        "model_report":Value::Null,
        "scope":"Call indices refer to run.calls, starting at zero. Records and acquisition failures describe only the current collection obtained in this run. Null findings mean no matching current review. Check the original task for scope and possible omitted alternatives. Suggestions and model reports are unverified."
    });
    let mut space = 2048;
    if let Some(ids) = state.get("required_evidence").and_then(Value::as_array) {
        for id in ids.iter().filter(|id| id.is_string()) {
            append(&mut out, "required_evidence", id.clone(), &mut space);
        }
    }
    out
}

/// The CLI can persist a readable discovery task's setup failure even when
/// there is no policy trace. A dispatch count alone cannot establish effects.
pub fn failed_discovery_run(task: &Value, stop: &str, stage: &str, dispatched: usize) -> Value {
    let empty = HostState::new();
    let state = task["state"].as_object().unwrap_or(&empty);
    let mut handoff = outline(task, state, stop);
    handoff["stage"] = json!(stage);
    handoff["attempted"] = json!(format!(
        "Reached {stage}. The session dispatched {dispatched} tool requests. No policy trace is available."
    ));
    handoff["blocker"] = json!(format!(
        "The host failed during {stage}. See the recorded error."
    ));
    let mut steps = Vec::new();
    if dispatched > 0 {
        steps.push(
            "Check the uncertain effects of previous dispatches before repeating any request.",
        );
    }
    steps.push("Resolve the recorded error, check the task and tool configuration, then start a new run with a new output path.");
    handoff["next_steps"] = json!(steps);
    json!({"schema":"eal.tool-use-run/1","task_id":task.get("id"),"stop":stop,
        "tool_dispatches":dispatched,"attempts":[],"calls":[],"handoff":handoff,
        "host_variant":{"requires_discovery_review":true}})
}

fn append(out: &mut Value, key: &str, item: Value, remaining: &mut usize) {
    let size = item.to_string().len() + 1;
    if size <= *remaining {
        *remaining -= size;
        out[key].as_array_mut().expect("handover list").push(item);
    } else {
        let omitted = format!("{key}_omitted");
        out[&omitted] = json!(out[&omitted].as_u64().unwrap_or(0) + 1);
    }
}

// Keep the observation status distinct from its use in the assessment.
// In particular a failed calculation need not imply another tool failure.
fn collection(out: &mut Value, calls: &[Value]) {
    let Some((index, call)) = calls
        .iter()
        .enumerate()
        .rev()
        .find(|(_, c)| c["tool"].as_str().is_some_and(discovery::acquires))
    else {
        return;
    };
    let Some(result) = policy::result_value(&call["response"]) else {
        return;
    };
    let current = if call["tool"] == "eal_execute" {
        &result["collection"]
    } else {
        result
    };
    if !out["collection_id"].is_string() || current["collection_id"] != out["collection_id"] {
        return;
    }
    out["collection_call"] = json!(index);
    let Some(records) = current["records"].as_object() else {
        return;
    };
    let (mut record_space, mut error_space) = (8192, 4096);
    for (id, record) in records {
        let tool = record["tool"].as_str();
        let status = record["status"].as_str();
        append(
            out,
            "records",
            json!({"evidence_id":id,"tool":tool,"status":status,
            "run_id":record["run_id"].as_str()}),
            &mut record_space,
        );
        if tool.is_some() && status == Some("error") {
            let kind = record["error"]["type"].as_str().filter(|s| {
                s.len() <= 80 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            });
            append(
                out,
                "acquisition_failures",
                json!({"evidence_id":id,"tool":tool,"error_type":kind}),
                &mut error_space,
            );
        }
    }
}

fn next(out: &Value, permitted: bool) -> (String, Vec<String>) {
    let mut steps = Vec::new();
    let reason = match out["stop"].as_str() {
        Some("transport_error") => {
            steps.push("Establish the uncertain request's effects from the server and workspace before deciding whether it is safe to repeat.".into());
            "A tool request has an uncertain outcome."
        }
        Some("generation_error") => {
            steps.push(
                "Inspect the generation error in the last attempt and restore model execution."
                    .into(),
            );
            "Model generation failed."
        }
        Some("stalled") => "The host refused two consecutive requests to finish.",
        Some("step_limit") => "The run exhausted its step allowance.",
        _ => "The model requested a stop. Check its account against the trace.",
    };
    let findings = &out["findings"];
    if permitted {
        steps.push("Inspect the covered review and the last tool result. In a fresh run, verify the assessment and review again before requesting finish.".into());
        return (
            format!(
                "{reason} The review met the discovery requirements but the run ended without an accepted finish."
            ),
            steps,
        );
    }
    for failure in out["acquisition_failures"]
        .as_array()
        .unwrap()
        .iter()
        .take(4)
    {
        steps.push(format!("Inspect the failed acquisition of {} assigned to {} and check its inputs. Obtain the observation for the original scope and verify its provenance before relying on it.", failure["evidence_id"], failure["tool"]));
    }
    if out["assessment"]["assessment_complete"] == false {
        steps.push(
            "Inspect the assessment diagnostics and resolve the incomplete computation.".into(),
        );
    }
    let gap = if findings["evidence_coverage"] == "open" {
        for id in findings["unresolved_evidence"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .take(4)
        {
            let evidence = &findings["evidence"][id];
            if evidence["check_fields"]
                .as_array()
                .is_some_and(|fields| !fields.is_empty())
            {
                steps.push(format!(
                    "For {id}, check {} against the predicates in the original declaration.",
                    evidence["check_fields"]
                ));
            }
        }
        steps.push("Work through the listed gaps and their dependencies. Check affected assumptions, methods and competing explanations against the original declarations.".into());
        "The current review lists outstanding checks."
    } else if out["assessment"]["assessment_complete"] == false {
        "The assessment is incomplete."
    } else if out["assessment"].is_object() {
        steps.push("Inspect any review errors. In the next run, obtain an assessment and request eal_review_discovery for its ID and the operator's required evidence.".into());
        "There is no matching review that permits completion."
    } else if out["collection_id"].is_string() {
        steps.push("Verify the retained collection against the task. If it remains applicable, use eal_reason with that collection_id.".into());
        "There is no current assessment."
    } else {
        steps.push("Check the last attempt and any tool errors. Confirm the task, permissions and sources before acquiring the required observations.".into());
        "There is no current collection."
    };
    steps.push("Collect again if observations must change. Reassess and review the required evidence in a new run. Keep the conclusion open until those checks justify it.".into());
    (format!("{reason} {gap}"), steps)
}

pub(super) fn build(
    task: &Value,
    state: &HostState,
    report: &Value,
    discovery: &Discovery,
    model: Option<Value>,
) -> Value {
    let mut out = outline(task, state, report["stop"].as_str().unwrap());
    let calls = report["calls"].as_array().unwrap();
    let attempts = report["attempts"].as_array().unwrap();
    let mut checks = Vec::new();
    for (i, call) in calls.iter().enumerate() {
        let outcome = if call.get("host_error").is_some() {
            "host_error"
        } else if call["response"]["isError"] == true {
            "tool_error"
        } else {
            "reply"
        };
        let initiator = call
            .get("initiated_by")
            .and_then(Value::as_str)
            .unwrap_or("model");
        checks.push(
            json!({"call":i, "tool":call["tool"], "outcome":outcome, "initiated_by":initiator}),
        );
    }
    if let Some(tool) = attempts.last().and_then(|a| a.get("uncertain_tool")) {
        checks.push(json!({"tool":tool,"outcome":"uncertain","attempt":attempts.len()-1}));
    }
    out["attempted"] = json!(format!(
        "Recorded {} attempts, {} tool replies and {} requests with uncertain outcomes. Inspect run.attempts for rejected proposals and errors.",
        attempts.len(),
        calls.len(),
        report["uncertain_tool_call_attempts"]
    ));
    out["checks"] = json!(checks);
    out["collection_id"] = json!(state.get("collection_id").and_then(Value::as_str));
    collection(&mut out, calls);
    if out["collection_id"].is_string() {
        out["collection_origin"] = json!(if out["collection_call"].is_null() {
            "supplied"
        } else {
            "run"
        });
    }
    out["assessment"] = json!(discovery.assessment);
    // The index is granted only by the identity and coverage checks that
    // govern completion. Never infer currency from a sampled prompt summary.
    if let Some(i) = discovery.review_call {
        let review = policy::result_value(&calls[i]["response"]).expect("matched review");
        out["review_call"] = json!(i);
        out["findings"] = gaps::findings(review);
    }
    out["model_report"] = json!(model);
    let (blocker, mut steps) = next(&out, discovery.accepted.is_some());
    if let Some(i) = discovery.advice_call {
        out["advice_call"] = json!(i);
        steps.push(format!("Inspect revision advice and its limits in run.calls[{i}]. Test any proposed change against the evidence before relying on it."));
    }
    out["blocker"] = json!(blocker);
    out["next_steps"] = json!(steps);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_partial_inventory_counts_whole_omissions_and_excludes_raw_payloads() {
        let oversized = "α".repeat(5000);
        let task = json!({"request":oversized, "state":{"claim":"repair","required_evidence":[oversized,"trace"]}});
        let mut out = outline(&task, task["state"].as_object().unwrap(), "step_limit");
        out["collection_id"] = json!("current");
        let failure = json!({"tool":"reader","status":"error","error":{"type":"PermissionError","message":"private path"}});
        let call = json!({"tool":"eal_collect","response":{"structuredContent":{
            "collection_id":"current","records":{
                (oversized.clone()):failure,"trace":failure,"observed":{"tool":"reader","status":"ok","value":"private value"},
                "derived":{"tool":null,"status":"error","error":{"type":"ValueError"}}
            }
        }}});
        collection(&mut out, &[call]);
        assert_eq!(out["request_omitted"], true);
        assert!(out["operator_request"].is_null());
        assert_eq!(out["required_evidence"], json!(["trace"]));
        assert_eq!(out["records"].as_array().unwrap().len(), 3);
        for key in [
            "required_evidence_omitted",
            "records_omitted",
            "acquisition_failures_omitted",
        ] {
            assert_eq!(out[key], 1);
        }
        assert_eq!(
            out["acquisition_failures"],
            json!([{"evidence_id":"trace","tool":"reader","error_type":"PermissionError"}])
        );
        assert!(!out.to_string().contains("private"));
    }
}
