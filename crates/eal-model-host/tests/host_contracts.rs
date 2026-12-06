use eal_model_host::{
    contract::{Catalogue, CompletionGuard, RunOptions, ScriptGenerator, Session, SessionError},
    host::{run_policy, validate_integer_tokens},
    policy::{self, Action},
};
use serde_json::{Value, json};

fn tools() -> Catalogue {
    [("eal_validate".into(),json!({"inputSchema":{"type":"object","properties":{"source":{"type":"string"}},"required":["source"],"additionalProperties":false}})),
     ("eal_reason".into(),json!({"inputSchema":{"type":"object","properties":{}}})),
     ("eal_collect_claim".into(),json!({"inputSchema":{"type":"object","properties":{}}}))].into_iter().collect()
}
fn state() -> serde_json::Map<String, Value> {
    json!({"source":"A","context":{"location":"B"},"now":"2026-01-02T03:04:05Z","claim":"outcome"})
        .as_object()
        .unwrap()
        .clone()
}

#[test]
fn authoritative_source_context_time_claim_and_ids_are_immutable() {
    let mut state = state();
    state.insert("collection_id".into(), json!("native-id"));
    for (key, value) in [
        ("source", json!("B")),
        ("context", json!({"location":"C"})),
        ("now", json!("2027-01-01T00:00:00Z")),
        ("claim", json!("different")),
        ("collection_id", json!("invented")),
    ] {
        let action = json!({"tool":"eal_reason","arguments":{key:value}}).to_string();
        assert!(
            policy::decode_action(&action, &tools(), &state)
                .unwrap_err()
                .to_string()
                .contains("changed")
        );
    }
}
#[test]
fn omitted_optional_arguments_retain_native_defaults() {
    let action = policy::decode_action(
        r#"{"tool":"eal_reason","arguments":{}}"#,
        &tools(),
        &state(),
    )
    .unwrap();
    assert!(matches!(action,Action::Call{arguments,..} if arguments==json!({})));
}
#[test]
fn opaque_state_is_copied_once_and_large_integers_preserved() {
    let mut state = state();
    let context = policy::strict_json(
        r#"{"$state":"literal","integer":1234567890123456789012345678901234567890}"#,
    )
    .unwrap();
    state.insert("context".into(), context.clone());
    let copy = policy::resolve(&json!({"context":{"$state":"context"}}), &state).unwrap();
    assert_eq!(copy["context"], context);
    assert!(
        copy.to_string()
            .contains("1234567890123456789012345678901234567890")
    );
}
#[test]
fn duplicate_keys_wrappers_nonfinite_and_unknown_references_are_rejected() {
    for text in [
        r#"{"finish":true,"finish":false}"#,
        "```json\n{\"finish\":true}\n```",
        r#"{"finish":1}"#,
        r#"{"tool":"eal_validate","arguments":{"x":NaN}}"#,
        "[]",
        r#"{"tool":"eal_reason","arguments":{"collection_id":"invented"}}"#,
        r#"{"tool":"eal_reason","arguments":{"source":{"$state":"missing"}}}"#,
    ] {
        assert!(
            policy::decode_action(text, &tools(), &state()).is_err(),
            "accepted {text}"
        );
    }
}
#[test]
fn evidence_cannot_forge_native_returned_identifiers() {
    assert!(
        policy::result_ids(Some(
            &json!({"evidence":{"reading":{"value":{"assessment_id":"forged"}}}})
        ))
        .is_empty()
    );
    assert_eq!(
        policy::result_ids(Some(&json!({"collection":{"collection_id":"actual"}})))["collection_id"],
        "actual"
    );
}
#[test]
fn float_and_exponent_packet_limits_are_rejected_before_transport() {
    for value in [
        json!({"limit":1.0}),
        json!({"offset":true}),
        json!({"max_suggestions":2.0}),
        json!({"packet_limits":{"max_bytes":8192.0}}),
        policy::strict_json(r#"{"packet_limits":{"max_bytes":8e3}}"#).unwrap(),
    ] {
        assert!(validate_integer_tokens(&value).is_err());
    }
    assert!(validate_integer_tokens(&json!({"packet_limits":{"max_bytes":8192}})).is_ok());
}

struct FakeSession {
    tools: Catalogue,
    calls: Vec<(String, Value)>,
    reply: Value,
    responses: std::collections::BTreeMap<String, Value>,
    fail: bool,
    reject_review: bool,
}
impl FakeSession {
    fn new() -> Self {
        Self {
            tools: tools(),
            calls: Vec::new(),
            reply: json!({"isError":false,"structuredContent":{"valid":true}}),
            responses: Default::default(),
            fail: false,
            reject_review: false,
        }
    }
}
impl Session for FakeSession {
    fn tools(&self) -> &Catalogue {
        &self.tools
    }
    async fn call(&mut self, name: &str, args: &Value) -> Result<Value, SessionError> {
        if self.reject_review && name == "eal_review_discovery" {
            return Err(SessionError::Admission("review arguments rejected".into()));
        }
        self.calls.push((name.into(), args.clone()));
        if self.fail {
            Err(SessionError::Transport("connection lost after send".into()))
        } else if let Some(reply) = self.responses.get(name) {
            Ok(reply.clone())
        } else if name == "eal_collect_claim" {
            Ok(json!({"structuredContent":{"collection_id":"native-collection"}}))
        } else if name == "eal_reason" {
            Ok(json!({"structuredContent":{"assessment_id":"native-assessment"}}))
        } else {
            Ok(self.reply.clone())
        }
    }
}
fn task() -> Value {
    json!({"id":"test","request":"Validate source.","state":state()})
}
fn script(values: &[&str]) -> ScriptGenerator {
    ScriptGenerator::new(values.iter().map(|s| s.to_string()))
}

#[tokio::test]
async fn ordinary_tasks_can_correct_repeated_early_finish_proposals() {
    let mut session = FakeSession::new();
    let mut generator = script(&[
        r#"{"finish":true}"#,
        r#"{"finish":true}"#,
        r#"{"tool":"eal_validate","arguments":{"source":{"$state":"source"}}}"#,
        r#"{"finish":true}"#,
    ]);
    let result = run_policy(
        &mut session,
        &task(),
        &mut generator,
        &RunOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(result["stop"], "finished");
    assert!(result["attempts"][0]["error"].is_string());
    assert!(result["attempts"][1]["error"].is_string());
    assert_eq!(session.calls.len(), 1);
}
#[tokio::test]
async fn duplicate_calls_are_not_replayed() {
    let mut session = FakeSession::new();
    let call = r#"{"tool":"eal_validate","arguments":{"source":{"$state":"source"}}}"#;
    let mut generator = script(&[call, call, r#"{"finish":true}"#]);
    let result = run_policy(
        &mut session,
        &task(),
        &mut generator,
        &RunOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(session.calls.len(), 1);
    assert!(
        result["attempts"][1]["error"]
            .as_str()
            .unwrap()
            .contains("already completed")
    );
}
#[tokio::test]
async fn uncertain_transport_stops_after_one_send() {
    let mut session = FakeSession::new();
    session.fail = true;
    let mut generator =
        script(&[r#"{"tool":"eal_validate","arguments":{"source":{"$state":"source"}}}"#]);
    let result = run_policy(
        &mut session,
        &task(),
        &mut generator,
        &RunOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(result["stop"], "transport_error");
    assert_eq!(session.calls.len(), 1);
    assert!(result.get("handoff").is_none());
}
#[tokio::test]
async fn filtered_exposure_is_enforced_at_proposal_boundary() {
    let mut session = FakeSession::new();
    let mut task = task();
    task["allowed_tools"] = json!(["eal_validate"]);
    let mut generator = script(&[
        r#"{"tool":"eal_reason","arguments":{}}"#,
        r#"{"tool":"eal_validate","arguments":{"source":{"$state":"source"}}}"#,
        r#"{"finish":true}"#,
    ]);
    let result = run_policy(&mut session, &task, &mut generator, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(session.calls.len(), 1);
    assert_eq!(session.calls[0].0, "eal_validate");
    assert_eq!(result["allowed_tools"], json!(["eal_validate"]));
}
#[tokio::test]
async fn tool_error_cannot_finish_successfully() {
    let mut session = FakeSession::new();
    session.reply = json!({"isError":true,"content":[{"type":"text","text":"missing result"}]});
    let mut generator = script(&[
        r#"{"tool":"eal_validate","arguments":{"source":{"$state":"source"}}}"#,
        r#"{"finish":true}"#,
        r#"{"stop":"failed"}"#,
    ]);
    let result = run_policy(
        &mut session,
        &task(),
        &mut generator,
        &RunOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(result["stop"], "failed");
    assert!(result["attempts"][1]["error"].is_string());
}
#[tokio::test]
async fn enhanced_completion_requires_operator_requested_assessment_and_actual_collection_id() {
    let mut session = FakeSession::new();
    let mut task = task();
    task["requires_assessment"] = true.into();
    let mut generator = script(&[
        r#"{"tool":"eal_collect_claim","arguments":{}}"#,
        r#"{"finish":true}"#,
        r#"{"tool":"eal_reason","arguments":{"collection_id":{"$state":"collection_id"}}}"#,
        r#"{"finish":true}"#,
    ]);
    let options = RunOptions {
        completion_guard: CompletionGuard::AssessmentRequested,
        ..Default::default()
    };
    let result = run_policy(&mut session, &task, &mut generator, &options)
        .await
        .unwrap();
    assert_eq!(result["stop"], "finished");
    assert_eq!(session.calls.len(), 2);
    assert_eq!(session.calls[1].1["collection_id"], "native-collection");
    assert!(
        result["attempts"][1]["error"]
            .as_str()
            .unwrap()
            .contains("incomplete")
    );
    assert_eq!(result["state_ids"]["assessment_id"], "native-assessment");
}
#[tokio::test]
async fn baseline_allows_collection_only_success_when_requested() {
    let mut session = FakeSession::new();
    let mut generator = script(&[
        r#"{"tool":"eal_collect_claim","arguments":{}}"#,
        r#"{"finish":true}"#,
    ]);
    let result = run_policy(
        &mut session,
        &task(),
        &mut generator,
        &RunOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(result["stop"], "finished");
    assert_eq!(session.calls.len(), 1);
}
#[tokio::test]
async fn stale_initial_assessment_cannot_complete_new_collection() {
    let mut session = FakeSession::new();
    let mut task = task();
    task["requires_assessment"] = true.into();
    task["state"]["assessment_id"] = json!("old-assessment");
    let mut generator = script(&[
        r#"{"tool":"eal_collect_claim","arguments":{}}"#,
        r#"{"finish":true}"#,
        r#"{"stop":"failed"}"#,
    ]);
    let options = RunOptions {
        completion_guard: CompletionGuard::AssessmentRequested,
        ..Default::default()
    };
    let result = run_policy(&mut session, &task, &mut generator, &options)
        .await
        .unwrap();
    assert_eq!(result["stop"], "failed");
    assert!(
        result["attempts"][1]["error"]
            .as_str()
            .unwrap()
            .contains("incomplete")
    );
}
#[tokio::test]
async fn canonical_call_identity_blocks_reordered_duplicate_arguments() {
    let mut session = FakeSession::new();
    let mut generator = script(&[
        r#"{"tool":"eal_validate","arguments":{"source":"A","context":{"location":"B"}}}"#,
        r#"{"tool":"eal_validate","arguments":{"context":{"location":"B"},"source":"A"}}"#,
        r#"{"finish":true}"#,
    ]);
    let options = RunOptions {
        canonical_call_identity: true,
        ..Default::default()
    };
    let result = run_policy(&mut session, &task(), &mut generator, &options)
        .await
        .unwrap();
    assert_eq!(session.calls.len(), 1);
    assert!(
        result["attempts"][1]["error"]
            .as_str()
            .unwrap()
            .contains("already completed")
    );
}

fn observational_tools() -> Catalogue {
    let mut catalogue = tools();
    catalogue.insert("eal_reason".into(), json!({"inputSchema":{"type":"object","required":["source","context"],"properties":{"source":{"type":"string"},"context":{"type":"object"},"collection_id":{"anyOf":[{"type":"string","minLength":1},{"type":"null"}]}},"additionalProperties":false}}));
    catalogue.insert("eal_compile_aspic".into(), json!({"inputSchema":{"type":"object","required":["source","context","collection_id","goal"],"properties":{"collection_id":{"type":"string","minLength":1}}}}));
    catalogue.insert("eal_packet".into(), json!({"inputSchema":{"type":"object","required":["assessment_id"],"properties":{"assessment_id":{"type":"string","minLength":1}}}}));
    catalogue.insert("custom_query".into(), json!({"inputSchema":{"type":"object","required":["query"],"properties":{"query":{"type":"string"},"assessment_id":{"type":"string"}}}}));
    catalogue.insert("both_ids".into(), json!({"inputSchema":{"type":"object","required":["collection_id","assessment_id"],"properties":{}}}));
    catalogue
}

#[test]
fn observational_scope_uses_actual_required_ids_and_explicit_reason_policy_only() {
    use eal_model_host::host::evidence_guided_catalogue;
    let catalogue = observational_tools();
    let mut state = state();
    let initial = evidence_guided_catalogue(&catalogue, &state);
    assert!(!initial.contains_key("eal_reason")); // Explicit scope beyond native optional semantics.
    assert!(!initial.contains_key("eal_compile_aspic"));
    assert!(!initial.contains_key("eal_packet"));
    assert!(!initial.contains_key("both_ids"));
    assert!(initial.contains_key("custom_query")); // Authored query and optional assessment ID stay legal.
    assert!(initial.contains_key("eal_validate")); // Authored source is not a routing prerequisite.
    for invalid in [
        Value::Null,
        json!(""),
        json!(123),
        json!({"id":"collection"}),
    ] {
        state.insert("collection_id".into(), invalid);
        let offered = evidence_guided_catalogue(&catalogue, &state);
        assert!(!offered.contains_key("eal_reason"));
        assert!(!offered.contains_key("eal_compile_aspic"));
    }
    state.insert("collection_id".into(), json!("native-collection"));
    let after_collection = evidence_guided_catalogue(&catalogue, &state);
    assert!(after_collection.contains_key("eal_reason"));
    assert!(after_collection.contains_key("eal_compile_aspic"));
    assert!(!after_collection.contains_key("both_ids"));
    state.insert("assessment_id".into(), json!("native-assessment"));
    let after_assessment = evidence_guided_catalogue(&catalogue, &state);
    assert!(after_assessment.contains_key("eal_packet"));
    assert!(after_assessment.contains_key("both_ids"));
    assert_eq!(after_assessment["eal_reason"], catalogue["eal_reason"]);
}

struct RecordingGenerator {
    script: ScriptGenerator,
    messages: Vec<Vec<Value>>,
}
impl RecordingGenerator {
    fn new(actions: &[&str]) -> Self {
        Self {
            script: script(actions),
            messages: Vec::new(),
        }
    }
}
impl eal_model_host::contract::Generator for RecordingGenerator {
    fn generate(
        &mut self,
        messages: &[Value],
        max_new_tokens: usize,
    ) -> anyhow::Result<eal_model_host::contract::Generation> {
        self.messages.push(messages.to_vec());
        eal_model_host::contract::Generator::generate(&mut self.script, messages, max_new_tokens)
    }
}

#[tokio::test]
async fn evidence_guidance_off_preserves_baseline_messages_and_optional_collection_omission() {
    let mut session = FakeSession::new();
    session.tools = observational_tools();
    let expected_messages = policy::messages_for(&task(), &session.tools, &state(), &[]).unwrap();
    let mut generator = RecordingGenerator::new(&[
        r#"{"tool":"eal_reason","arguments":{"source":{"$state":"source"},"context":{"$state":"context"}}}"#,
        r#"{"finish":true}"#,
    ]);
    let run = run_policy(
        &mut session,
        &task(),
        &mut generator,
        &RunOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(run["stop"], "finished");
    assert_eq!(generator.messages[0], expected_messages);
    assert_eq!(
        session.calls[0].1,
        json!({"source":"A","context":{"location":"B"}})
    );
    assert!(run["attempts"][0].get("visible_tools").is_none());
    assert!(run.get("discovered_catalogue").is_none());
}

#[tokio::test]
async fn evidence_guidance_recomputes_after_native_ids_without_replacing_calls_or_arguments() {
    let mut session = FakeSession::new();
    session.tools = observational_tools();
    let original_catalogue = session.tools.clone();
    let mut generator = RecordingGenerator::new(&[
        r#"{"tool":"eal_reason","arguments":{"source":{"$state":"source"},"context":{"$state":"context"}}}"#,
        r#"{"tool":"eal_collect_claim","arguments":{"source":{"$state":"source"},"context":{"$state":"context"},"claim":{"$state":"claim"}}}"#,
        r#"{"tool":"eal_reason","arguments":{"source":{"$state":"source"},"context":{"$state":"context"},"collection_id":{"$state":"collection_id"}}}"#,
        r#"{"finish":true}"#,
    ]);
    let options = RunOptions {
        max_steps: 4,
        evidence_guided: true,
        ..Default::default()
    };
    let run = run_policy(&mut session, &task(), &mut generator, &options)
        .await
        .unwrap();
    let offered = |step: usize, name: &str| {
        run["attempts"][step]["visible_tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == name)
    };
    assert_eq!(run["stop"], "finished");
    assert!(!offered(0, "eal_reason"));
    assert!(!offered(1, "eal_compile_aspic"));
    assert!(offered(2, "eal_reason"));
    assert!(offered(2, "eal_compile_aspic"));
    assert!(offered(3, "eal_packet"));
    assert!(
        run["attempts"][0]["error"]
            .as_str()
            .unwrap()
            .contains("unavailable")
    );
    assert_eq!(session.calls.len(), 2);
    assert_eq!(
        session.calls[0],
        (
            "eal_collect_claim".into(),
            json!({"source":"A","context":{"location":"B"},"claim":"outcome"})
        )
    );
    assert_eq!(
        session.calls[1],
        (
            "eal_reason".into(),
            json!({"source":"A","context":{"location":"B"},"collection_id":"native-collection"})
        )
    );
    assert_eq!(session.tools, original_catalogue);
    assert_eq!(
        run["discovered_catalogue"],
        serde_json::to_value(original_catalogue).unwrap()
    );
    assert_eq!(
        run["host_variant"]["evidence_guided"]["native_schema_changed"],
        false
    );
}

#[tokio::test]
async fn evidence_guidance_intersects_operator_scope_and_retains_generation_failure_menu() {
    let mut session = FakeSession::new();
    session.tools = observational_tools();
    let mut task = task();
    task["allowed_tools"] = json!(["eal_collect_claim", "eal_packet"]);
    let mut generator = RecordingGenerator::new(&[]);
    let options = RunOptions {
        evidence_guided: true,
        ..Default::default()
    };
    let run = run_policy(&mut session, &task, &mut generator, &options)
        .await
        .unwrap();
    assert_eq!(run["stop"], "generation_error");
    assert_eq!(
        run["attempts"][0]["visible_tools"],
        json!(["eal_collect_claim"])
    );
    assert_eq!(
        run["allowed_tools"],
        json!(["eal_collect_claim", "eal_packet"])
    );
    assert!(session.calls.is_empty());
}

#[cfg(unix)]
fn reject_invalid_cli_bundle_before_native_spawn(bad_files: bool) {
    use std::{fs, os::unix::fs::PermissionsExt, process::Command};
    let temporary = tempfile::tempdir().unwrap();
    let base = temporary.path().join("base");
    let adapter = temporary.path().join("adapter");
    if bad_files {
        fs::create_dir(&base).unwrap();
        fs::create_dir(&adapter).unwrap();
        // The real pin rejects these bytes before any tensor can be loaded.
        fs::write(base.join("config.json"), b"{}").unwrap();
    }
    let workspace = temporary.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let marker = workspace.join("native-spawned.marker");
    let executable = temporary.path().join("operator-native-sentinel");
    // This operator-owned test executable has no interpolated paths or inputs.
    fs::write(
        &executable,
        b"#!/bin/sh\nprintf invoked > native-spawned.marker\nexit 93\n",
    )
    .unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
    let task = temporary.path().join("task.json");
    fs::write(&task, serde_json::to_vec(&json!({"request":"Validate supplied source.","state":{"source":"language \"EAL/4\"\n","context":{}}})).unwrap()).unwrap();
    let trace = temporary.path().join("failure.json");
    let binary = env!("CARGO_BIN_EXE_eal-model-host");

    let verification = Command::new(binary)
        .arg("verify")
        .arg("--base")
        .arg(&base)
        .arg("--adapter")
        .arg(&adapter)
        .output()
        .unwrap();
    assert!(!verification.status.success());
    assert!(verification.stdout.is_empty());
    assert!(String::from_utf8_lossy(&verification.stderr).contains("pinned base model"));

    let run = Command::new(binary)
        .arg("run")
        .arg("--task")
        .arg(&task)
        .arg("--base")
        .arg(&base)
        .arg("--adapter")
        .arg(&adapter)
        .arg("--native-executable")
        .arg(&executable)
        .arg("--workspace")
        .arg(&workspace)
        .arg("--output")
        .arg(&trace)
        .output()
        .unwrap();
    assert!(!run.status.success());
    let retained: Value = serde_json::from_slice(&fs::read(trace).unwrap()).unwrap();
    assert_eq!(retained["status"], "failed");
    assert!(
        retained["error"]
            .as_str()
            .unwrap()
            .contains("pinned base model")
    );
    assert!(retained.get("run").is_none());
    assert_eq!(retained["configuration"]["prefix_cache"], true);
    assert!(
        !marker.exists(),
        "invalid bundle must never start the native executable"
    );
}

#[cfg(unix)]
#[test]
fn cli_missing_bundle_fails_closed_and_retains_failure_without_starting_mcp() {
    reject_invalid_cli_bundle_before_native_spawn(false);
}

#[cfg(unix)]
#[test]
fn cli_bad_bundle_fails_closed_and_retains_failure_without_starting_mcp() {
    reject_invalid_cli_bundle_before_native_spawn(true);
}

#[test]
fn discovery_gaps_survive_projection_and_oversized_details_remain_explicit() {
    let mut reply = json!({"structuredContent":{"claim":"outcome","claim_status":"supported",
        "assessment_complete":true,"evidence_coverage":"open","unresolved_evidence":["trace"]}});
    let compact = policy::summary(&reply, "eal_review_discovery");
    assert_eq!(compact["unresolved_evidence"], json!(["trace"]));
    reply["structuredContent"]["unresolved_evidence"] = json!(["a".repeat(3500)]);
    let bounded = policy::summary(&reply, "eal_review_discovery");
    assert_eq!(bounded["details_omitted"], true);
    assert_eq!(bounded["claim_status"], "supported");
    assert_eq!(bounded["evidence_coverage"], "open");
    assert!(bounded.get("unresolved_evidence").is_none());
}

const ASSESS: &str = r#"{"tool":"eal_reason","arguments":{"source":{"$state":"source"},"context":{"$state":"context"},"now":{"$state":"now"},"collection_id":{"$state":"collection_id"}}}"#;
const REVIEW: &str = r#"{"tool":"eal_review_discovery","arguments":{"source":{"$state":"source"},"claim":{"$state":"claim"},"required_evidence":{"$state":"required_evidence"},"assessment_id":{"$state":"assessment_id"}}}"#;
const FINISH: &str = r#"{"finish":true}"#;
const UNAVAILABLE: &str = r#"{"stop":"unavailable","question":"Was the trace recorded?","attempted":"Requested the trace","blocker":"Need permission to read it"}"#;
const COLLECT: &str = r#"{"tool":"eal_collect_claim","arguments":{"source":{"$state":"source"},"claim":{"$state":"claim"},"context":{"$state":"context"}}}"#;

fn discovery_task() -> (FakeSession, Value) {
    let mut session = FakeSession::new();
    session
        .tools
        .insert("eal_review_discovery".into(), json!({}));
    session.responses.insert("eal_reason".into(),json!({"structuredContent":{
        "valid":true,"complete":true,"claims":{"outcome":{"status":"contested"}},
        "assessment_id":"native-assessment","collection_id":"native-collection",
        "assessed_at":"2026-01-02T03:04:05Z","source_digest":"source","context_fingerprint":"context","method_registry_fingerprint":"methods"
    }}));
    session.responses.insert(
        "eal_collect_claim".into(),
        json!({"structuredContent":{
            "source_digest":"source","context":{"location":"B"},"collection_id":"later"
        }}),
    );
    session.reply = json!({"structuredContent":{"schema":"EAL/discovery-review/1",
        "collection_id":"native-collection","assessed_at":"2026-01-02T03:04:05Z","source_digest":"source","context_fingerprint":"context","method_registry_fingerprint":"methods",
        "claim":"outcome","assessment_id":"native-assessment","assessment_complete":true,
        "undeclared_evidence":[],"disconnected_evidence":[],"unresolved_evidence":[],"missing_provenance":[],"inconclusive_reviews":[],"unresolved_methods":[],
        "evidence_coverage":"covered","claim_status":"contested","required_evidence":["trace"]}});
    let mut task = task();
    task["requires_discovery_review"] = json!(true);
    task["state"]["required_evidence"] = json!(["trace"]);
    task["state"]["collection_id"] = json!("native-collection");
    (session, task)
}

fn host_handoff(run: &Value) -> &Value {
    assert!(run.get("accepted_review").is_none());
    let handoff = &run["handoff"];
    assert_eq!(handoff["origin"], "host");
    assert_eq!(handoff["stop"], run["stop"]);
    assert_eq!(handoff["claim"], "outcome");
    for field in ["question", "attempted", "blocker"] {
        assert!(
            handoff[field]
                .as_str()
                .is_some_and(|s| !s.trim().is_empty()),
            "{field}: {handoff}"
        );
    }
    let steps = handoff["next_steps"].as_array().unwrap();
    assert!(!steps.is_empty());
    assert!(
        steps
            .iter()
            .all(|s| s.as_str().is_some_and(|s| !s.trim().is_empty()))
    );
    handoff
}

#[tokio::test]
async fn guarded_finish_requires_review_but_allows_a_completed_adverse_finding() {
    let (mut session, task) = discovery_task();
    let weakened = REVIEW.replace(r#"{"$state":"required_evidence"}"#, r#"["other"]"#);
    let mut generator = script(&[ASSESS, &weakened, REVIEW, FINISH]);
    let result = run_policy(&mut session, &task, &mut generator, &RunOptions::default())
        .await
        .unwrap();
    assert!(result["attempts"][1]["error"].is_string());
    assert!(result["attempts"][2].get("host_action").is_none());
    assert_eq!(session.calls.len(), 2);
    assert_eq!(result["stop"], "finished");
    assert_eq!(
        result["last_result"]["structuredContent"]["claim_status"],
        "contested"
    );
}

#[tokio::test]
async fn early_finish_invokes_one_task_bound_review_then_shows_the_result() {
    for covered in [true, false] {
        let (mut session, task) = discovery_task();
        if !covered {
            session.reply["structuredContent"]["evidence_coverage"] = json!("open");
            session.reply["structuredContent"]["unresolved_evidence"] = json!(["trace"]);
        }
        let mut generator =
            RecordingGenerator::new(&[ASSESS, FINISH, FINISH, FINISH, FINISH, UNAVAILABLE]);
        let run = run_policy(&mut session, &task, &mut generator, &RunOptions::default())
            .await
            .unwrap();
        assert_eq!(session.calls.len(), 2);
        assert_eq!(session.calls[1].0, "eal_review_discovery");
        assert_eq!(
            session.calls[1].1,
            json!({
                "source":"A","claim":"outcome","assessment_id":"native-assessment","required_evidence":["trace"]
            })
        );
        assert_eq!(run["attempts"][1]["action"], json!({"finish":true}));
        assert_eq!(
            run["attempts"][1]["host_action"]["tool"],
            "eal_review_discovery"
        );
        assert_eq!(run["calls"][1]["initiated_by"], "host");
        let next_prompt = generator.messages[2][1]["content"].as_str().unwrap();
        assert!(next_prompt.contains(&format!(r#""finish_permitted":{covered}"#)));
        if covered {
            assert!(next_prompt.contains(r#""evidence_coverage":"covered""#));
            assert_eq!(run["stop"], "finished");
            assert_eq!(run["attempts"].as_array().unwrap().len(), 3);
            assert_eq!(run["accepted_review"]["claim_status"], "contested");
            assert!(run.get("handoff").is_none());
        } else {
            for messages in &generator.messages[2..] {
                let prompt = messages[1]["content"].as_str().unwrap();
                assert!(prompt.contains(r#""unresolved_evidence":["trace"]"#));
            }
            assert_eq!(run["stop"], "stalled");
            assert_eq!(run["attempts"].as_array().unwrap().len(), 4);
            assert!(run["attempts"][2].get("host_action").is_none());
            assert!(run["attempts"][3].get("host_action").is_none());
            let handoff = host_handoff(&run);
            assert_eq!(handoff.get("model_report"), Some(&Value::Null));
            assert_eq!(handoff["assessment"]["assessment_id"], "native-assessment");
            assert_eq!(handoff["collection_origin"], "supplied");
            assert_eq!(handoff.get("collection_call"), Some(&Value::Null));
            assert_eq!(handoff["records"], json!([]));
            assert_eq!(handoff["acquisition_failures"], json!([]));
            assert_eq!(handoff["findings"]["unresolved_evidence"], json!(["trace"]));
        }
    }
}

#[tokio::test]
async fn host_review_on_the_final_step_cannot_supply_a_second_finish() {
    let (mut session, task) = discovery_task();
    let mut generator = script(&[ASSESS, FINISH, FINISH]);
    let run = run_policy(
        &mut session,
        &task,
        &mut generator,
        &RunOptions {
            max_steps: 2,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(session.calls.len(), 2);
    assert_eq!(run["calls"][1]["initiated_by"], "host");
    assert_eq!(run["stop"], "step_limit");
    let handoff = host_handoff(&run);
    assert_eq!(handoff["assessment"]["claim_status"], "contested");
    assert_eq!(handoff["findings"]["unresolved_evidence"], json!([]));
    assert_eq!(run["review_summary"]["finish_permitted"], true);
}

#[tokio::test]
async fn discovery_can_stop_before_review_without_inventing_findings() {
    for (actions, max_steps, stop) in [
        (vec![], 2, "generation_error"),
        (vec![ASSESS], 1, "step_limit"),
        (vec![FINISH, FINISH], 3, "stalled"),
    ] {
        let (mut session, task) = discovery_task();
        let run = run_policy(
            &mut session,
            &task,
            &mut script(&actions),
            &RunOptions {
                max_steps,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(run["stop"], stop);
        let handoff = host_handoff(&run);
        assert_eq!(handoff["collection_id"], "native-collection");
        assert_eq!(handoff["collection_origin"], "supplied");
        assert_eq!(
            handoff["required_evidence"],
            task["state"]["required_evidence"]
        );
        assert_eq!(handoff.get("findings"), Some(&Value::Null));
        assert_eq!(handoff.get("model_report"), Some(&Value::Null));
        if actions == [ASSESS] {
            assert_eq!(handoff["assessment"]["assessment_id"], "native-assessment");
            assert_eq!(session.calls.len(), 1);
        } else {
            assert_eq!(handoff.get("assessment"), Some(&Value::Null));
            assert!(session.calls.is_empty());
        }
    }
}

#[tokio::test]
async fn intervening_proposals_break_the_finish_loop_and_model_reports_stay_attributed() {
    // A distinct proposal can be refused before dispatch or perform real work.
    for intervening in [REVIEW, COLLECT] {
        let (mut session, task) = discovery_task();
        let mut generator = script(&[FINISH, intervening, FINISH, UNAVAILABLE]);
        let run = run_policy(&mut session, &task, &mut generator, &RunOptions::default())
            .await
            .unwrap();
        assert_eq!(run["stop"], "unavailable");
        let handoff = host_handoff(&run);
        let proposal: Value = serde_json::from_str(UNAVAILABLE).unwrap();
        assert_eq!(handoff["model_report"], proposal);
        assert_ne!(handoff["attempted"], proposal["attempted"]);
        assert_ne!(handoff["blocker"], proposal["blocker"]);
        assert_eq!(handoff["acquisition_failures"], json!([]));
    }
}

#[tokio::test]
async fn rejected_host_review_does_not_count_as_a_dispatch_between_finish_proposals() {
    let (mut session, task) = discovery_task();
    session.reject_review = true;
    let mut generator = script(&[ASSESS, FINISH, FINISH, UNAVAILABLE]);
    let run = run_policy(&mut session, &task, &mut generator, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(run["stop"], "stalled");
    assert_eq!(session.calls.len(), 1);
    assert_eq!(run["attempts"].as_array().unwrap().len(), 3);
    assert_eq!(run["attempts"][1]["error"], "review arguments rejected");
    let handoff = host_handoff(&run);
    assert_eq!(handoff["checks"].as_array().unwrap().len(), 1);
    assert_eq!(handoff.get("findings"), Some(&Value::Null));
}

#[tokio::test]
async fn early_finish_cannot_override_the_operator_tool_allowlist() {
    let (mut session, mut task) = discovery_task();
    task["allowed_tools"] = json!(["eal_reason"]);
    let mut generator = script(&[ASSESS, FINISH, UNAVAILABLE]);
    let run = run_policy(&mut session, &task, &mut generator, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(session.calls.len(), 1);
    assert!(run["attempts"][1].get("host_action").is_none());
    assert_eq!(run["stop"], "unavailable");
}

#[tokio::test]
async fn early_finish_cannot_trigger_review_of_a_superseded_assessment() {
    let (mut session, task) = discovery_task();
    let mut generator = script(&[ASSESS, COLLECT, FINISH, UNAVAILABLE]);
    let run = run_policy(&mut session, &task, &mut generator, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(session.calls.len(), 2);
    assert!(run["attempts"][2].get("host_action").is_none());
    assert_eq!(run["stop"], "unavailable");
}

#[tokio::test]
async fn open_incomplete_or_mismatched_reviews_cannot_finish_even_with_support() {
    for (field, value) in [
        ("evidence_coverage", json!("open")),
        ("assessment_complete", json!(false)),
        ("assessment_id", json!("other")),
        ("collection_id", json!("other")),
        ("source_digest", json!("other")),
        ("context_fingerprint", json!("other")),
        ("method_registry_fingerprint", json!("other")),
        ("assessed_at", json!("2026-01-02T03:04:06Z")),
        ("required_evidence", json!(["other"])),
        ("claim_status", json!("unsupported")),
        ("missing_provenance", Value::Null),
        ("inconclusive_reviews", json!(["trace"])),
        ("unresolved_methods", json!(["rival"])),
        ("unresolved_methods", Value::Null),
        ("claim", json!("other")),
        ("schema", Value::Null),
    ] {
        let (mut session, task) = discovery_task();
        session.responses.get_mut("eal_reason").unwrap()["structuredContent"]["claims"]["outcome"]
            ["status"] = json!("supported");
        session.reply["structuredContent"]["claim_status"] = json!("supported");
        session.reply["structuredContent"][field] = value;
        let mut generator = script(&[ASSESS, REVIEW, FINISH, UNAVAILABLE]);
        let result = run_policy(&mut session, &task, &mut generator, &RunOptions::default())
            .await
            .unwrap();
        assert_eq!(result["stop"], "unavailable", "{field}: {result}");
        assert!(result["attempts"][2]["error"].is_string());
        assert_eq!(result["review_summary"]["is_error"], true);
        assert!(result["review_summary"].get("evidence_coverage").is_none());
        assert_eq!(host_handoff(&result).get("findings"), Some(&Value::Null));
    }
}

#[tokio::test]
async fn reviewing_history_after_collection_keeps_the_result_only_in_the_trace() {
    let (mut session, task) = discovery_task();
    let mut generator = RecordingGenerator::new(&[ASSESS, COLLECT, REVIEW, FINISH, UNAVAILABLE]);
    let result = run_policy(&mut session, &task, &mut generator, &RunOptions::default())
        .await
        .unwrap();
    let historical = &result["calls"][2]["response"]["structuredContent"];
    assert_eq!(historical["collection_id"], "native-collection");
    assert_eq!(historical["evidence_coverage"], "covered");
    assert_eq!(result["state_ids"]["collection_id"], "later");
    assert_eq!(result["stop"], "unavailable");
    assert!(result.get("accepted_review").is_none());
    assert!(result.get("review_summary").is_none());
    let handoff = host_handoff(&result);
    assert_eq!(handoff["collection_id"], "later");
    assert_eq!(handoff.get("assessment"), Some(&Value::Null));
    assert_eq!(handoff.get("findings"), Some(&Value::Null));
    let prompt = generator.messages[3][1]["content"].as_str().unwrap();
    assert!(prompt.contains(r#""current_review":false"#));
    assert!(!prompt.contains(r#""evidence_coverage":"covered""#));
}

#[tokio::test]
async fn explicit_review_of_incomplete_assessment_keeps_its_gaps_visible() {
    let (mut session, task) = discovery_task();
    session.responses.get_mut("eal_reason").unwrap()["structuredContent"]["complete"] =
        json!(false);
    let review = &mut session.reply["structuredContent"];
    review["assessment_complete"] = json!(false);
    review["evidence_coverage"] = json!("open");
    review["unresolved_methods"] = json!(["rival"]);
    let mut generator = script(&[ASSESS, REVIEW, FINISH, UNAVAILABLE]);
    let result = run_policy(&mut session, &task, &mut generator, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(result["stop"], "unavailable");
    assert_eq!(result["review_summary"]["finish_permitted"], false);
    assert_eq!(result["review_summary"]["evidence_coverage"], "open");
    assert_eq!(
        result["review_summary"]["unresolved_methods"],
        json!(["rival"])
    );
    let handoff = host_handoff(&result);
    assert_eq!(handoff["findings"]["unresolved_methods"], json!(["rival"]));
    let steps = handoff["next_steps"].to_string().to_lowercase();
    assert!(
        steps.contains("diagnostics") && steps.contains("gaps"),
        "{steps}"
    );
}

#[tokio::test]
async fn collecting_again_reopens_a_reviewed_investigation() {
    let (mut session, task) = discovery_task();
    let mut generator = RecordingGenerator::new(&[ASSESS, REVIEW, COLLECT, FINISH, UNAVAILABLE]);
    let result = run_policy(&mut session, &task, &mut generator, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(result["stop"], "unavailable");
    assert!(result["attempts"][3]["error"].is_string());
    let before = generator.messages[2][1]["content"].as_str().unwrap();
    let after = generator.messages[3][1]["content"].as_str().unwrap();
    assert!(before.contains(r#""finish_permitted":true"#));
    assert!(!after.contains(r#""finish_permitted":true"#));
    assert!(result.get("review_summary").is_none());
    let handoff = host_handoff(&result);
    assert_eq!(handoff["collection_id"], "later");
    assert_eq!(handoff.get("assessment"), Some(&Value::Null));
    assert_eq!(handoff.get("findings"), Some(&Value::Null));
}

#[tokio::test]
async fn failed_acquisition_cannot_be_undone_by_a_successful_lookup() {
    let (mut session, task) = discovery_task();
    session
        .responses
        .insert("eal_collect_claim".into(), json!({"isError":true}));
    session.tools.insert("eal_explain".into(), json!({}));
    session.responses.insert(
        "eal_explain".into(),
        session.responses["eal_reason"].clone(),
    );
    let explain =
        r#"{"tool":"eal_explain","arguments":{"assessment_id":{"$state":"assessment_id"}}}"#;
    let mut generator = script(&[ASSESS, REVIEW, COLLECT, explain, FINISH, UNAVAILABLE]);
    let result = run_policy(&mut session, &task, &mut generator, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(result["stop"], "unavailable");
    assert!(result["state_ids"].get("collection_id").is_none());
    assert!(result.get("accepted_review").is_none());
    assert_eq!(session.calls.len(), 4);
    let handoff = host_handoff(&result);
    assert_eq!(
        handoff["model_report"]["question"],
        "Was the trace recorded?"
    );
    assert_eq!(handoff.get("collection_id"), Some(&Value::Null));
    assert_eq!(handoff.get("assessment"), Some(&Value::Null));
    assert_eq!(handoff.get("findings"), Some(&Value::Null));
}

#[tokio::test]
async fn discovery_requires_the_task_time_context_and_collection_even_if_native_arguments_are_optional()
 {
    let (mut session, task) = discovery_task();
    let mut proposals = Vec::new();
    for field in ["now", "context", "collection_id"] {
        let mut action: Value = serde_json::from_str(ASSESS).unwrap();
        action["arguments"].as_object_mut().unwrap().remove(field);
        proposals.push(action.to_string());
    }
    proposals.push(UNAVAILABLE.into());
    let result = run_policy(
        &mut session,
        &task,
        &mut ScriptGenerator::new(proposals),
        &RunOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(result["stop"], "unavailable");
    assert!(session.calls.is_empty());
}

#[tokio::test]
async fn repeat_permission_is_bounded_and_specific_to_retained_access_failures() {
    let reordered = r#"{"tool":"eal_collect_claim","arguments":{"claim":{"$state":"claim"},"context":{"$state":"context"},"source":{"$state":"source"}}}"#;
    for (allowed, error, expected) in [
        (false, "FileNotFoundError", 1),
        (true, "FileNotFoundError", 2),
        (true, "PermissionError", 2),
        (true, "RuntimeError", 1),
        (true, "ok", 1),
    ] {
        let (mut session, mut task) = discovery_task();
        task["allow_discovery_retry"] = json!(allowed);
        let record = if error == "ok" {
            json!({"tool":"reader","status":"ok"})
        } else {
            json!({"tool":"reader","status":"error","error":{"type":error}})
        };
        session.responses.get_mut("eal_collect_claim").unwrap()["structuredContent"]["records"] =
            json!({"trace":record});
        let mut proposals = script(&[COLLECT, reordered, COLLECT, UNAVAILABLE]);
        let result = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
            .await
            .unwrap();
        assert_eq!(result["stop"], "unavailable");
        assert_eq!(session.calls.len(), expected, "{allowed} {error}");
        let handoff = host_handoff(&result);
        if error == "ok" {
            assert_eq!(handoff["acquisition_failures"], json!([]));
        } else {
            assert_eq!(handoff["acquisition_failures"][0]["evidence_id"], "trace");
            assert_eq!(handoff["acquisition_failures"][0]["error_type"], error);
        }
    }
}

#[tokio::test]
async fn a_new_collection_replaces_acquisition_errors_even_if_generation_then_fails() {
    let (mut session, task) = discovery_task();
    session.responses.get_mut("eal_collect_claim").unwrap()["structuredContent"]["records"] =
        json!({"trace":{"tool":"reader","status":"error","error":{"type":"PermissionError"}}});
    session.tools.insert("eal_collect".into(), json!({}));
    session.responses.insert(
        "eal_collect".into(),
        json!({"structuredContent":{
            "source_digest":"source", "context":{"location":"B"}, "collection_id":"replacement",
            "records":{"trace":{"tool":"reader","status":"ok"}}
        }}),
    );
    let collect = r#"{"tool":"eal_collect","arguments":{"source":{"$state":"source"},"context":{"$state":"context"},"evidence_ids":["trace"]}}"#;
    let mut generator = script(&[COLLECT, collect]);
    let run = run_policy(&mut session, &task, &mut generator, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(run["stop"], "generation_error");
    assert_eq!(
        run["calls"][0]["response"]["structuredContent"]["records"]["trace"]["error"]["type"],
        "PermissionError"
    );
    let handoff = host_handoff(&run);
    assert_eq!(handoff["collection_id"], "replacement");
    assert_eq!(handoff["collection_origin"], "run");
    assert_eq!(handoff["collection_call"], 1);
    assert_eq!(handoff["acquisition_failures"], json!([]));
}

#[tokio::test]
async fn permission_never_replays_uncertain_dispatch() {
    let (mut session, mut task) = discovery_task();
    task["allow_discovery_retry"] = json!(true);
    session.fail = true;
    let mut proposals = script(&[COLLECT, COLLECT]);
    let result = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(result["stop"], "transport_error");
    assert_eq!(session.calls.len(), 1);
    assert!(result["state_ids"].get("collection_id").is_none());
    assert_eq!(result["uncertain_tool_call_attempts"], 1);
    let handoff = host_handoff(&result);
    assert_eq!(handoff.get("collection_id"), Some(&Value::Null));
    assert_eq!(handoff.get("collection_origin"), Some(&Value::Null));
    assert_eq!(handoff["acquisition_failures"], json!([]));
    assert!(handoff["blocker"].as_str().unwrap().contains("uncertain"));
    assert_eq!(handoff["checks"][0]["tool"], "eal_collect_claim");
    assert_eq!(handoff["checks"][0]["outcome"], "uncertain");
    assert!(
        handoff["next_steps"][0]
            .as_str()
            .unwrap()
            .contains("before")
    );
}

#[tokio::test]
async fn changing_order_or_omitting_the_claim_cannot_repeat_an_acquisition() {
    let (mut session, task) = discovery_task();
    session.tools.insert("eal_collect".into(), json!({}));
    session.tools.insert("eal_execute".into(), json!({}));
    let mut proposals = script(&[
        r#"{"tool":"eal_collect","arguments":{"source":"A","context":{"location":"B"},"evidence_ids":["z","a"]}}"#,
        r#"{"tool":"eal_collect","arguments":{"source":"A","context":{"location":"B"},"evidence_ids":["a","z"]}}"#,
        r#"{"tool":"eal_execute","arguments":{"source":"A","context":{"location":"B"},"now":{"$state":"now"}}}"#,
        UNAVAILABLE,
    ]);
    let result = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(result["stop"], "unavailable");
    assert_eq!(session.calls.len(), 1);
    assert_eq!(session.calls[0].1["evidence_ids"], json!(["z", "a"]));
}

const ADVICE: &str = "eal_suggest_revisions";
const REQUEST: &str = r#"{"tool":"eal_suggest_revisions","arguments":{"source":{"$state":"source"},"claim":{"$state":"claim"},"assessment_id":{"$state":"assessment_id"}}}"#;
const WITH_SCOPE: &str = r#"{"tool":"eal_suggest_revisions","arguments":{"source":{"$state":"source"},"claim":{"$state":"claim"},"assessment_id":{"$state":"assessment_id"},"required_evidence":{"$state":"required_evidence"},"necessary_conditions":{"$state":"necessary_conditions"}}}"#;

fn advice_task() -> (FakeSession, Value) {
    let (mut session, mut task) = discovery_task();
    session.tools.insert(ADVICE.into(), json!({}));
    task["allowed_tools"] = json!(session.tools.keys().collect::<Vec<_>>());
    task["state"]["necessary_conditions"] = json!([["trace", "alternative", "trace"]]);
    session.responses.insert(ADVICE.into(),json!({"structuredContent":{
        "schema":"EAL/revision-advice/1","advisory_only":true,
        "assessment_id":"native-assessment","collection_id":"native-collection",
        "claim":"outcome","claim_status":"contested","assessment_complete":true,
        "source_digest":"source","assessed_at":"2026-01-02T03:04:05Z",
        "context_fingerprint":"context","method_registry_fingerprint":"methods",
        "required_evidence":["trace"],"necessary_conditions":[["alternative", "trace"]],
        "evidence_coverage":"covered","condition_results":{"alternative":"unresolved","trace":"met"},
        "unmet_condition_indices":[],
        "analysis_complete":true,"analysis_limits":[],"suggestions_complete":true,"omitted_suggestions":0,
        "suggestions":[{"rule":"possible_condition_bypass","target":{"kind":"argument","id":"shortcut"},
            "basis":"structural","priority":2,"finding":"Check the path","action":"Inspect dependencies",
            "observed":{"condition_index":0,"raw":"private input"},"verify":"Reassess"}]
    }}));
    (session, task)
}

#[tokio::test]
async fn advice_requires_an_explicit_offer_and_cannot_rebind_historical_ids() {
    let (mut session, _) = advice_task();
    let mut task = task();
    task["state"]["assessment_id"] = json!("native-assessment");
    task["state"]["collection_id"] = json!("newer-collection");
    let mut proposals = RecordingGenerator::new(&[REQUEST, r#"{"stop":"unavailable"}"#]);
    let run = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
        .await
        .unwrap();
    assert!(session.calls.is_empty());
    assert!(run["attempts"][0]["error"].is_string());
    assert!(
        !proposals.messages[0][1]["content"]
            .as_str()
            .unwrap()
            .contains(ADVICE)
    );

    task["allowed_tools"] = json!([ADVICE]);
    let report = &mut session.responses.get_mut(ADVICE).unwrap()["structuredContent"];
    report["required_evidence"] = json!([]);
    report["necessary_conditions"] = json!([]);
    report["evidence_coverage"] = json!("no_inventory");
    report["condition_results"] = json!({});
    report["suggestions"][0]["rule"] = json!("compare_support_routes");
    report["suggestions"][0]["observed"] = json!({});
    let mut proposals = RecordingGenerator::new(&[REQUEST, FINISH]);
    let run = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(run["stop"], "finished");
    let prompt = proposals.messages[1][1]["content"].as_str().unwrap();
    assert!(prompt.contains("Inspect dependencies"));
    assert!(
        prompt.contains(r#""collection_id":"native-collection""#),
        "{prompt}"
    );
    assert!(
        prompt.contains(r#""collection_relation":"different_from_task""#),
        "{prompt}"
    );
    assert_eq!(run["state_ids"]["collection_id"], "newer-collection");
}

#[tokio::test]
async fn ordinary_advice_checks_the_assessment_made_in_this_run() {
    for mismatch in [false, true] {
        let (mut session, mut task) = advice_task();
        task["requires_discovery_review"] = json!(false);
        if mismatch {
            session.responses.get_mut(ADVICE).unwrap()["structuredContent"]["context_fingerprint"] =
                json!("different");
        }
        let mut proposals = script(&[ASSESS, WITH_SCOPE, FINISH, r#"{"stop":"unavailable"}"#]);
        let run = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
            .await
            .unwrap();
        assert_eq!(run["calls"][1]["host_error"].is_string(), mismatch);
        assert_eq!(
            run["stop"],
            if mismatch { "unavailable" } else { "finished" }
        );
    }
}

#[tokio::test]
async fn ordinary_lookup_that_changes_ids_removes_the_old_collection_comparison() {
    let (mut session, mut task) = advice_task();
    task["requires_discovery_review"] = json!(false);
    session.tools.insert("eal_explain".into(), json!({}));
    task["allowed_tools"] = json!(session.tools.keys().collect::<Vec<_>>());
    session.responses.insert(
        "eal_explain".into(),
        json!({"structuredContent":{"collection_id":"different"}}),
    );
    let mut proposals = RecordingGenerator::new(&[
        ASSESS,
        WITH_SCOPE,
        r#"{"tool":"eal_explain","arguments":{"assessment_id":{"$state":"assessment_id"}}}"#,
        FINISH,
    ]);
    let run = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(run["state_ids"]["collection_id"], "different");
    assert!(
        proposals.messages[2][1]["content"]
            .as_str()
            .unwrap()
            .contains("same_as_task")
    );
    assert!(
        !proposals.messages[3][1]["content"]
            .as_str()
            .unwrap()
            .contains("same_as_task")
    );
}

#[tokio::test]
async fn scalar_state_cannot_replace_the_whole_argument_object() {
    let (mut session, task) = advice_task();
    let mut proposals = script(&[
        ASSESS,
        r#"{"tool":"eal_suggest_revisions","arguments":{"$state":"assessment_id"}}"#,
        WITH_SCOPE,
        UNAVAILABLE,
    ]);
    let run = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(
        run["attempts"][1]["error"],
        "resolved arguments must be an object"
    );
    assert_eq!(session.calls.len(), 2);
    assert_eq!(run["handoff"]["advice_call"], 1);
}

#[test]
fn a_historical_report_must_identify_even_an_absent_collection() {
    let (mut session, _) = advice_task();
    let reply = session.responses.get_mut(ADVICE).unwrap();
    reply["structuredContent"]["collection_id"] = Value::Null;
    let view = policy::summary(reply, ADVICE);
    assert_eq!(view["is_error"], false);
    assert_eq!(view.get("collection_id"), Some(&Value::Null));
    reply["structuredContent"]
        .as_object_mut()
        .unwrap()
        .remove("collection_id");
    assert_eq!(policy::summary(reply, ADVICE)["is_error"], true);
    reply["structuredContent"]["collection_id"] = json!(7);
    assert_eq!(policy::summary(reply, ADVICE)["is_error"], true);
    reply["structuredContent"]["collection_id"] = Value::Null;
    reply["structuredContent"]["source_digest"] = Value::Null;
    assert_eq!(policy::summary(reply, ADVICE)["is_error"], true);
}

#[tokio::test]
async fn advice_preserves_operator_conditions_and_never_substitutes_for_discovery_review() {
    let (mut session, task) = advice_task();
    let mut proposals = RecordingGenerator::new(&[ASSESS, REQUEST, WITH_SCOPE, FINISH, FINISH]);
    let run = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(run["stop"], "finished", "{run}");
    assert!(run["attempts"][1]["error"].is_string());
    assert_eq!(session.calls[1].0, ADVICE);
    assert_eq!(
        session.calls[1].1["necessary_conditions"],
        task["state"]["necessary_conditions"]
    );
    let prompt = proposals.messages[3][1]["content"].as_str().unwrap();
    assert!(prompt.contains("Inspect dependencies"));
    assert!(!prompt.contains("private input"));
    assert_eq!(session.calls[2].0, "eal_review_discovery");
    assert_eq!(run["calls"][2]["initiated_by"], "host");
    assert_eq!(run["accepted_review"]["assessment_id"], "native-assessment");
}

#[tokio::test]
async fn unfinished_discovery_points_to_the_latest_matching_advice() {
    let (mut session, task) = advice_task();
    let distinct = WITH_SCOPE.replace(r#""arguments":{"#, r#""arguments":{"max_suggestions":2,"#);
    let mut proposals = RecordingGenerator::new(&[ASSESS, WITH_SCOPE, &distinct, UNAVAILABLE]);
    let run = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(run["handoff"]["advice_call"], 2);
    assert!(
        run["handoff"]["next_steps"]
            .to_string()
            .contains("run.calls[2]")
    );
    assert!(run["handoff"]["review_call"].is_null());
    assert!(run.get("accepted_review").is_none());
    assert!(
        proposals.messages[3][1]["content"]
            .as_str()
            .unwrap()
            .contains("same_as_task")
    );
}

#[tokio::test]
async fn superseded_advice_leaves_the_prompt_and_cannot_be_requested_as_current() {
    let (mut session, task) = advice_task();
    let distinct = WITH_SCOPE.replace(r#""arguments":{"#, r#""arguments":{"max_suggestions":2,"#);
    let mut proposals =
        RecordingGenerator::new(&[ASSESS, WITH_SCOPE, COLLECT, &distinct, UNAVAILABLE]);
    let run = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(session.calls.len(), 3);
    assert!(
        run["attempts"][3]["error"]
            .as_str()
            .unwrap()
            .contains("current assessment")
    );
    assert!(
        !proposals.messages[3][1]["content"]
            .as_str()
            .unwrap()
            .contains("Inspect dependencies")
    );
    assert_eq!(run["state_ids"]["collection_id"], "later");
    assert!(run["handoff"].get("advice_call").is_none());
    assert!(run.get("accepted_review").is_none());
}

#[tokio::test]
async fn inconsistent_advice_is_retained_but_cannot_supply_feedback_or_a_successful_last_call() {
    for (key, value) in [
        ("source_digest", json!("other")),
        ("assessment_id", json!("other")),
        ("necessary_conditions", json!([])),
        ("advisory_only", json!(false)),
        ("assessment_complete", json!(false)),
        ("analysis_limits", json!(["search exhausted"])),
    ] {
        let (mut session, task) = advice_task();
        session.responses.get_mut(ADVICE).unwrap()["structuredContent"][key] = value;
        let mut proposals =
            RecordingGenerator::new(&[ASSESS, REVIEW, WITH_SCOPE, FINISH, UNAVAILABLE]);
        let run = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
            .await
            .unwrap();
        assert_eq!(run["stop"], "unavailable", "{key}: {run}");
        assert!(run["calls"][2]["host_error"].is_string());
        assert_eq!(run["handoff"]["checks"][2]["outcome"], "host_error");
        assert!(run["handoff"].get("advice_call").is_none());
        assert_eq!(run["review_summary"]["finish_permitted"], true);
        assert_eq!(run["state_ids"]["assessment_id"], "native-assessment");
        assert!(
            !proposals.messages[3][1]["content"]
                .as_str()
                .unwrap()
                .contains("Inspect dependencies")
        );
    }
}

#[test]
fn advice_distinguishes_native_limits_and_prompt_omissions_without_changing_identifiers() {
    let (mut session, _) = advice_task();
    let reply = session.responses.get_mut(ADVICE).unwrap();
    let report = &mut reply["structuredContent"];
    report["suggestions_complete"] = json!(false);
    report["omitted_suggestions"] = json!(4);
    report["report_budget_limited"] = json!(true);
    let mut long = report["suggestions"][0].clone();
    long["target"]["id"] = json!("α\n".repeat(5000));
    report["suggestions"].as_array_mut().unwrap().push(long);
    let view = policy::summary(reply, ADVICE);
    assert!(view.to_string().len() <= 3000);
    assert_eq!(view["suggestions"][0]["target"]["id"], "shortcut");
    assert_eq!(view["suggestions"][0]["observed"]["condition_index"], 0);
    assert_eq!(view["suggestions"].as_array().unwrap().len(), 1);
    assert_eq!(view["report_omitted_suggestions"], 4);
    assert_eq!(view["report_budget_limited"], true);
    assert_eq!(view["model_omitted_suggestions"], 1);
    assert_eq!(view["report_suggestions_complete"], false);
    assert_eq!(view["advisory_only"], true);
    assert_eq!(view["details_omitted"], true);
    assert!(!view.to_string().contains("private input"));
    // Row two exhausted the prompt budget. Row three still has to be checked.
    reply["structuredContent"]["suggestions"]
        .as_array_mut()
        .unwrap()
        .push(json!({"rule":"incomplete"}));
    assert_eq!(policy::summary(reply, ADVICE)["is_error"], true);
}

#[tokio::test]
async fn ordinary_collection_supersedes_advice_even_on_tool_failure() {
    for failed in [false, true] {
        let (mut session, _) = advice_task();
        let mut task = task();
        task["allowed_tools"] = json!([ADVICE, "eal_collect_claim"]);
        task["state"]["assessment_id"] = json!("native-assessment");
        if failed {
            session
                .responses
                .insert("eal_collect_claim".into(), json!({"isError":true}));
        }
        let mut proposals = script(&[COLLECT, REQUEST, r#"{"stop":"unavailable"}"#]);
        let run = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
            .await
            .unwrap();
        assert_eq!(session.calls.len(), 1);
        assert!(
            run["attempts"][1]["error"]
                .as_str()
                .unwrap()
                .contains("another assessment")
        );
    }
}

#[test]
fn a_suggestion_must_refer_to_an_existing_group_and_its_recorded_outcome() {
    let (mut session, _) = advice_task();
    let reply = session.responses.get_mut(ADVICE).unwrap();
    for facts in [
        json!({"condition_index":1}),
        json!({"condition_index":0,"any_met":false}),
    ] {
        reply["structuredContent"]["suggestions"][0]["observed"] = facts;
        assert_eq!(policy::summary(reply, ADVICE)["is_error"], true);
    }
}

#[tokio::test]
async fn a_native_byte_limit_can_leave_fewer_suggestions_than_requested() {
    let (mut session, task) = advice_task();
    let reply = session.responses.get_mut(ADVICE).unwrap();
    let report = &mut reply["structuredContent"];
    report["report_budget_limited"] = json!(true);
    report["suggestions_complete"] = json!(false);
    report["omitted_suggestions"] = json!(1);
    let limited = WITH_SCOPE.replace(r#""arguments":{"#, r#""arguments":{"max_suggestions":3,"#);
    let mut proposals = RecordingGenerator::new(&[ASSESS, &limited, UNAVAILABLE]);
    let run = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
        .await
        .unwrap();
    assert_eq!(run["handoff"]["advice_call"], 1);
    let prompt = proposals.messages[2][1]["content"].as_str().unwrap();
    assert!(prompt.contains(r#""report_budget_limited":true"#));
    assert!(prompt.contains(r#""report_omitted_suggestions":1"#));
    let reply = session.responses.get_mut(ADVICE).unwrap();
    reply["structuredContent"]["report_budget_limited"] = json!("true");
    assert_eq!(policy::summary(reply, ADVICE)["is_error"], true);
}

#[tokio::test]
async fn advice_cannot_exceed_the_requested_limit() {
    let (mut session, task) = advice_task();
    let report = &mut session.responses.get_mut(ADVICE).unwrap()["structuredContent"];
    let mut extra = report["suggestions"][0].clone();
    extra["target"]["id"] = json!("another");
    report["suggestions"].as_array_mut().unwrap().push(extra);
    let limited = WITH_SCOPE.replace(r#""arguments":{"#, r#""arguments":{"max_suggestions":1,"#);
    let mut proposals = script(&[ASSESS, &limited, UNAVAILABLE]);
    let run = run_policy(&mut session, &task, &mut proposals, &RunOptions::default())
        .await
        .unwrap();
    assert!(run["calls"][1]["host_error"].is_string());
    assert!(run["handoff"].get("advice_call").is_none());
}

#[test]
fn unmet_count_survives_both_route_and_prompt_limits() {
    let (mut session, _) = advice_task();
    let reply = session.responses.get_mut(ADVICE).unwrap();
    let report = &mut reply["structuredContent"];
    report["analysis_complete"] = json!(false);
    report["analysis_limits"] = json!(["Search limit", "No witness"]);
    report["suggestions_complete"] = json!(false);
    report["suggestions"][0]["action"] = json!("x".repeat(4000));
    report["condition_results"]["trace"] = json!("not_met");
    report["unmet_condition_indices"] = json!([0]);
    let view = policy::summary(reply, ADVICE);
    assert_eq!(view["suggestions"], json!([]));
    assert_eq!(view["unmet_condition_count"], 1);
    assert_eq!(view["analysis_limit_count"], 2);
    assert_eq!(view["analysis_complete"], false);
}

#[test]
fn advice_retains_diagnostic_witnesses_and_rejects_inconsistent_completion() {
    let (mut session, _) = advice_task();
    let reply = session.responses.get_mut(ADVICE).unwrap();
    let facts = json!({"example_gap":"upstream","requirements":"unresolved","omitted_inputs":["wire_path"],
        "predicate_failures":[{"path":"unit","issue":"not_met"}]});
    reply["structuredContent"]["suggestions"][0]["observed"] = facts.clone();
    reply["structuredContent"]["independent_checks"] = json!(["Inspect other causes"]);
    reply["structuredContent"]["condition_results"] =
        json!({"trace":"unresolved","alternative":"not_met"});
    assert_eq!(policy::summary(reply, ADVICE)["is_error"], true);
    reply["structuredContent"]["unmet_condition_indices"] = json!([0]);
    let view = policy::summary(reply, ADVICE);
    assert_eq!(view["independent_checks"][0], "Inspect other causes");
    assert_eq!(view["condition_results"]["trace"], "unresolved");
    assert_eq!(view["unmet_condition_count"], 1);
    assert_eq!(view["unmet_condition_indices"], json!([0]));
    assert_eq!(view["suggestions"][0]["observed"], facts);
    reply["structuredContent"]["assessment_complete"] = json!(false);
    assert_eq!(policy::summary(reply, ADVICE)["is_error"], true);
    reply["structuredContent"]["analysis_complete"] = json!(false);
    reply["structuredContent"]["analysis_limits"] = json!(["Interrupted"]);
    reply["structuredContent"]["suggestions_complete"] = json!(false);
    let view = policy::summary(reply, ADVICE);
    assert_eq!(view["first_analysis_limit"], "Interrupted");
    assert_eq!(view["analysis_complete"], false);
    assert_eq!(view["assessment_complete"], false);
}
