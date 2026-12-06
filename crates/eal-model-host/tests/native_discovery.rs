//! Exercise the completion rule with scripted proposals and an installed MCP server.
use eal_model_host::{
    contract::{Generation, Generator, RunOptions, ScriptGenerator, SessionConfig},
    host::{NativeSession, run_policy},
};
use serde_json::{Value, json};
use std::{fs, path::Path};

async fn fixture() -> anyhow::Result<(tempfile::TempDir, NativeSession, Value)> {
    let package =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/executable/root-cause");
    let work = tempfile::tempdir()?;
    for file in fs::read_dir(package)? {
        let file = file?;
        if file.file_type()?.is_file() {
            fs::copy(file.path(), work.path().join(file.file_name()))?;
        }
    }
    let mut config = SessionConfig::new(
        std::env::var("EAL_MODEL_NATIVE")?.into(),
        work.path().into(),
    );
    config.registry = Some(work.path().join("tools.toml"));
    let session = NativeSession::connect(config).await?;
    let task = json!({
        "requires_discovery_review":true, "request":"Review the repair",
        "state":{
            "source":fs::read_to_string(work.path().join("case.eal"))?,
            "context":{}, "now":"2026-11-15T09:01:00Z", "claim":"repair",
            "required_evidence":["regression","deployment","override"]
        }
    });
    Ok((work, session, task))
}

fn action(tool: &str, keys: &[&str]) -> Value {
    let mut args = json!({});
    for key in keys {
        args[key] = json!({"$state": key});
    }
    json!({"tool":tool, "arguments":args})
}

fn execute() -> Value {
    action("eal_execute", &["source", "context", "claim", "now"])
}

fn review() -> Value {
    action(
        "eal_review_discovery",
        &["source", "claim", "assessment_id", "required_evidence"],
    )
}

#[tokio::test]
#[ignore = "requires installed native companions and EAL_MODEL_NATIVE, see docs/local-model-host.md"]
async fn operator_server_and_scripted_finish() -> anyhow::Result<()> {
    let (_work, mut session, mut task) = fixture().await?;
    for (extra, expected) in [("override", "finished"), ("forgotten", "unavailable")] {
        task["state"]["required_evidence"] = json!(["deployment", extra]);
        let proposals = [
            execute(),
            json!({"finish":true}),
            json!({"finish":true}),
            json!({"stop":"unavailable","question":"Where is the missing observation?","attempted":"Executed the repair case and reviewed its checks","blocker":"The source omits an operator requirement"}),
        ];
        let mut generator = ScriptGenerator::new(proposals.iter().map(ToString::to_string));
        let report =
            run_policy(&mut session, &task, &mut generator, &RunOptions::default()).await?;
        assert_eq!(report["attempts"][1]["action"], json!({"finish":true}));
        assert_eq!(
            report["attempts"][1]["host_action"]["tool"],
            "eal_review_discovery"
        );
        assert_eq!(report["calls"][1]["initiated_by"], "host");
        assert_eq!(report["calls"].as_array().unwrap().len(), 2);
        assert_eq!(
            report["attempts"].as_array().unwrap().len(),
            if expected == "finished" { 3 } else { 4 }
        );
        assert_eq!(report["stop"], expected, "{report}");
        assert_eq!(
            report["calls"][1]["response"]["structuredContent"]["claim_status"],
            "supported"
        );
        if expected == "unavailable" {
            assert_eq!(report["handoff"]["model_report"], proposals[3]);
            assert_eq!(
                report["handoff"]["findings"]["undeclared_evidence"],
                json!(["forgotten"])
            );
        } else {
            assert!(report.get("handoff").is_none());
        }
    }
    session.close().await
}

#[tokio::test]
#[ignore = "requires installed native companions and EAL_MODEL_NATIVE, see docs/local-model-host.md"]
async fn withheld_trace_produces_a_handoff_and_a_fresh_run_can_finish() -> anyhow::Result<()> {
    let (work, mut session, task) = fixture().await?;
    let path = work.path().join("override.json");
    let bytes = fs::read(&path)?;
    fs::remove_file(&path)?;
    let proposals = || {
        ScriptGenerator::new(
            std::iter::once(execute().to_string())
                .chain(std::iter::repeat_n(json!({"finish":true}).to_string(), 4)),
        )
    };
    let options = RunOptions::default();
    let stalled = run_policy(&mut session, &task, &mut proposals(), &options).await?;
    assert_eq!(stalled["stop"], "stalled");
    assert!(stalled.get("accepted_review").is_none());
    assert_eq!(stalled["attempts"].as_array().unwrap().len(), 4);
    assert_eq!(stalled["calls"].as_array().unwrap().len(), 2);
    let review = &stalled["calls"][1]["response"]["structuredContent"];
    let handoff = &stalled["handoff"];
    assert_eq!(handoff["origin"], "host");
    assert_eq!(handoff["claim"], "repair");
    assert_eq!(handoff.get("model_report"), Some(&Value::Null));
    assert_eq!(
        handoff["assessment"]["assessment_id"],
        review["assessment_id"]
    );
    assert_eq!(handoff["collection_id"], review["collection_id"]);
    assert_eq!(handoff["collection_call"], 0);
    assert_eq!(handoff["review_call"], 1);
    assert_eq!(handoff["checks"][1]["initiated_by"], "host");
    assert_eq!(handoff["acquisition_failures"].as_array().unwrap().len(), 1);
    assert_eq!(
        handoff["acquisition_failures"][0]["evidence_id"],
        "override"
    );
    assert_eq!(
        handoff["acquisition_failures"][0]["error_type"],
        "FileNotFoundError"
    );
    let findings = &handoff["findings"];
    for field in [
        "undeclared_evidence",
        "disconnected_evidence",
        "unresolved_evidence",
        "missing_provenance",
        "inconclusive_reviews",
        "unresolved_methods",
    ] {
        assert_eq!(findings[field], review[field], "{field}");
    }
    assert_eq!(
        findings["unresolved_evidence"],
        json!(["override", "wire_path"])
    );
    assert_eq!(findings["missing_provenance"], json!(["override"]));
    assert_eq!(findings["evidence"]["override"]["tool"], "decision_trace");
    assert_eq!(
        findings["evidence"]["override"]["check_fields"],
        json!(["used_override"])
    );
    assert_eq!(
        findings["evidence"]["wire_path"]["check_fields"],
        json!([
            "used_override",
            "selected_source",
            "decoder_input",
            "decoder_unit",
            "applied_scale",
            "decoded_ms"
        ])
    );
    assert_eq!(
        findings["evidence"]["wire_path"]["other_predicate_count"],
        0
    );
    assert_eq!(
        findings["evidence"]["wire_path"]["depends_on"],
        json!(["override"])
    );
    assert_eq!(
        findings["objections"]["bypass"]["premises"],
        json!(["configured_delay"])
    );
    assert_eq!(findings["objections"]["bypass"]["status"], "inactive");
    assert_eq!(findings["objections"]["bypass"]["affected"], true);
    assert_eq!(
        findings["assumptions"]["matching_builds"]["validation"],
        "deployment"
    );
    assert_eq!(findings["reasoning"]["reproduce_delay"]["affected"], true);
    assert_eq!(findings["arguments"]["verify_patch"]["affected"], true);
    assert_eq!(
        findings["affected_claims"],
        json!(["attribution", "configured_delay", "diagnosis", "repair"])
    );
    assert_eq!(findings["claims"]["diagnosis"], "supported");
    assert_eq!(findings["claims"]["attribution"], "unsupported");
    assert_eq!(findings["claims"]["repair"], "unsupported");
    let steps = handoff["next_steps"].as_array().unwrap();
    let first = steps[0].as_str().unwrap().to_lowercase();
    for term in ["override", "decision_trace", "obtain", "provenance"] {
        assert!(first.contains(term), "{first}");
    }
    assert!(steps.iter().any(|step| {
        let text = step.as_str().unwrap();
        [
            "wire_path",
            "selected_source",
            "decoder_input",
            "decoder_unit",
            "applied_scale",
        ]
        .iter()
        .all(|field| text.contains(field))
    }));
    assert!(
        steps
            .iter()
            .any(|step| step.as_str().unwrap().contains("review"))
    );

    // Same task and server, but the operator restores access and starts a new run.
    fs::write(path, bytes)?;
    let recovered = run_policy(&mut session, &task, &mut proposals(), &options).await?;
    assert_eq!(recovered["stop"], "finished");
    assert_eq!(recovered["accepted_review"]["claim_status"], "supported");
    assert_ne!(
        recovered["accepted_review"]["collection_id"],
        handoff["collection_id"]
    );
    assert!(recovered.get("handoff").is_none());
    assert_eq!(
        recovered["review_summary"]["gap_counts"]["unresolved_evidence"],
        0
    );
    session.close().await
}

// Change one external input immediately before the next acquisition. Keep the
// source, task, server and assessment time fixed throughout the investigation.
struct ChangeInput {
    actions: std::vec::IntoIter<Value>,
    path: std::path::PathBuf,
    replacement: Option<Vec<u8>>,
}

impl Generator for ChangeInput {
    fn generate(&mut self, _: &[Value], _: usize) -> anyhow::Result<Generation> {
        let action = self.actions.next().expect("scripted action");
        if action == "change" {
            fs::write(&self.path, self.replacement.take().unwrap())?;
            return self.generate(&[], 0);
        }
        Ok(Generation::scripted(action.to_string()))
    }
}

#[tokio::test]
#[ignore = "requires installed native companions and EAL_MODEL_NATIVE, see docs/local-model-host.md"]
async fn historical_explanation_cannot_restore_superseded_evidence() -> anyhow::Result<()> {
    let (work, mut session, task) = fixture().await?;
    let path = work.path().join("regression.json");
    let mut control: Value = serde_json::from_slice(&fs::read(&path)?)?;
    control["value"]["candidate_ms"] = json!(1);
    let mut script = ChangeInput {
        path,
        replacement: Some(serde_json::to_vec(&control)?),
        actions: vec![
            execute(),
            review(),
            json!("change"),
            action("eal_collect_claim", &["source", "claim", "context"]),
            action("eal_explain", &["assessment_id"]),
            json!({"finish":true}),
            action("eal_reason", &["source", "context", "collection_id", "now"]),
            review(),
            json!({"finish":true}),
        ]
        .into_iter(),
    };
    let report = run_policy(
        &mut session,
        &task,
        &mut script,
        &RunOptions {
            max_steps: 8,
            ..Default::default()
        },
    )
    .await?;
    let calls = &report["calls"];
    let old = &calls[1]["response"]["structuredContent"];
    let new = &calls[2]["response"]["structuredContent"];
    assert_eq!(old["claim_status"], "supported");
    assert_eq!(new["records"]["regression"]["value"]["candidate_ms"], 1);
    assert_ne!(old["collection_id"], new["collection_id"]);
    assert_eq!(
        calls[3]["response"]["structuredContent"]["collection_id"],
        old["collection_id"]
    );
    assert!(report["attempts"][4]["error"].is_string());
    assert_eq!(calls[4]["arguments"]["collection_id"], new["collection_id"]);
    assert_eq!(report["stop"], "finished");
    assert_eq!(
        report["accepted_review"]["collection_id"],
        new["collection_id"]
    );
    assert_eq!(report["accepted_review"]["claim_status"], "unsupported");
    let independent = session.call("eal_reason",&json!({
        "source":task["state"]["source"],"context":{},"now":task["state"]["now"],"collection_id":new["collection_id"]
    })).await.map_err(|e| anyhow::anyhow!("{e}"))?;
    assert_eq!(
        independent["structuredContent"]["claims"]["repair"]["status"],
        "unsupported"
    );
    session.close().await
}

#[tokio::test]
#[ignore = "requires installed native companions and EAL_MODEL_NATIVE, see docs/local-model-host.md"]
async fn authorised_repeat_recovers_after_access_returns() -> anyhow::Result<()> {
    let (work, mut session, mut task) = fixture().await?;
    task["allow_discovery_retry"] = json!(true);
    let path = work.path().join("override.json");
    let bytes = fs::read(&path)?;
    fs::remove_file(&path)?;
    let mut script = ChangeInput {
        path,
        replacement: Some(bytes),
        actions: vec![
            execute(),
            review(),
            json!({"finish":true}),
            json!("change"),
            execute(),
            json!({"finish":true}),
            json!({"finish":true}),
        ]
        .into_iter(),
    };
    let report = run_policy(&mut session, &task, &mut script, &RunOptions::default()).await?;
    let first = &report["calls"][1]["response"]["structuredContent"];
    let second = &report["calls"][3]["response"]["structuredContent"];
    assert_eq!(report["calls"][3]["initiated_by"], "host");
    assert_eq!(first["evidence_coverage"], "open");
    assert!(report["attempts"][2]["error"].is_string());
    assert_eq!(second["evidence_coverage"], "covered");
    assert_ne!(first["collection_id"], second["collection_id"]);
    assert_eq!(report["stop"], "finished");
    assert_eq!(
        report["accepted_review"]["assessment_id"],
        second["assessment_id"]
    );
    assert_eq!(report["accepted_review"]["claim_status"], "supported");
    assert!(report.get("handoff").is_none());
    session.close().await
}

#[tokio::test]
#[ignore = "requires installed native companions and EAL_MODEL_NATIVE, see docs/local-model-host.md"]
async fn native_revision_finding_and_discovery_permission_remain_distinct() -> anyhow::Result<()> {
    let (work, mut session, mut task) = fixture().await?;
    let path = work.path().join("override.json");
    let mut trace: Value = serde_json::from_slice(&fs::read(&path)?)?;
    trace["value"]["decoder_unit"] = json!("ms");
    trace["value"]["applied_scale"] = json!(1000);
    fs::write(path, serde_json::to_vec(&trace)?)?;
    let source = task["state"]["source"].as_str().unwrap().replace(
        "  argument attribute =",
        "  argument shortcut = [premises diagnosis] via trace_selection => attribution\n  argument attribute =",
    );
    task["state"]["source"] = json!(source);
    task["state"]["claim"] = json!("attribution");
    task["state"]["required_evidence"] = json!(["override"]);
    task["state"]["necessary_conditions"] = json!([["wire_path"]]);
    task["allowed_tools"] = json!([
        "eal_execute",
        "eal_suggest_revisions",
        "eal_review_discovery"
    ]);
    let advice = action(
        "eal_suggest_revisions",
        &[
            "source",
            "claim",
            "assessment_id",
            "required_evidence",
            "necessary_conditions",
        ],
    );
    let proposals = [
        execute(),
        advice,
        json!({"finish":true}),
        json!({"finish":true}),
    ];
    let mut script = ScriptGenerator::new(proposals.iter().map(ToString::to_string));
    let run = run_policy(&mut session, &task, &mut script, &RunOptions::default()).await?;
    let call = &run["calls"][1];
    assert!(call.get("host_error").is_none(), "{call}");
    let report = &call["response"]["structuredContent"];
    assert_eq!(report["advisory_only"], true, "{call}");
    assert!(
        report["suggestions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["rule"] == "required_condition_bypassed" && s["target"]["id"] == "shortcut"),
        "{report}"
    );
    let view = eal_model_host::policy::summary(&call["response"], "eal_suggest_revisions");
    let first = &view["suggestions"][0];
    assert_eq!(first["target"]["id"], "shortcut");
    assert_eq!(
        first["observed"]["alternatives"],
        json!([{"id":"wire_path","requirements":"not_met"}])
    );
    assert_eq!(run["calls"][2]["initiated_by"], "host");
    assert_eq!(run["calls"][2]["tool"], "eal_review_discovery");
    assert_eq!(run["stop"], "finished");
    assert_eq!(
        run["accepted_review"]["assessment_id"],
        report["assessment_id"]
    );
    session.close().await
}
