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
            if expected == "finished" { 3 } else { 5 }
        );
        assert_eq!(report["stop"], expected, "{report}");
        assert_eq!(
            report["calls"][1]["response"]["structuredContent"]["claim_status"],
            "supported"
        );
    }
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
    session.close().await
}
