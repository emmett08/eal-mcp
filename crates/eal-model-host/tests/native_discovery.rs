//! Exercise the completion rule with scripted proposals and an installed MCP server.
use eal_model_host::{
    contract::{RunOptions, ScriptGenerator, SessionConfig},
    host::{NativeSession, run_policy},
};
use serde_json::json;

#[tokio::test]
#[ignore = "requires installed native companions and EAL_MODEL_NATIVE, see docs/local-model-host.md"]
async fn operator_server_and_scripted_finish() {
    let package = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/executable/root-cause");
    let work = tempfile::tempdir().unwrap();
    let native = std::env::var_os("EAL_MODEL_NATIVE")
        .expect("set EAL_MODEL_NATIVE to the installed eal-mcp");
    let mut config = SessionConfig::new(native.into(), work.path().into());
    config.registry = Some(package.join("tools.toml"));
    let mut session = NativeSession::connect(config).await.unwrap();
    for (extra, expected) in [("override", "finished"), ("forgotten", "unavailable")] {
        let task = json!({
            "requires_discovery_review":true, "request":"Review the repair",
            "state":{
                "source":std::fs::read_to_string(package.join("case.eal")).unwrap(),
                "context":{}, "now":"2026-11-15T09:01:00Z", "claim":"repair",
                "required_evidence":["deployment",extra]
            }
        });
        let copy = |key: &str| json!({"$state":key});
        let proposals = [
            json!({"tool":"eal_execute","arguments":{
                "source":copy("source"), "context":copy("context"),
                "claim":copy("claim"), "now":copy("now")
            }}),
            json!({"finish":true}),
            json!({"tool":"eal_review_discovery","arguments":{
                "source":copy("source"), "claim":copy("claim"),
                "assessment_id":copy("assessment_id"), "required_evidence":copy("required_evidence")
            }}),
            json!({"finish":true}),
            json!({"stop":"unavailable"}),
        ];
        let mut generator = ScriptGenerator::new(proposals.iter().map(ToString::to_string));
        let report = run_policy(&mut session, &task, &mut generator, &RunOptions::default())
            .await
            .unwrap();
        assert!(report["attempts"][1]["error"].is_string());
        assert_eq!(report["stop"], expected, "{report}");
        assert_eq!(
            report["calls"][1]["response"]["structuredContent"]["claim_status"],
            "supported"
        );
    }
    session.close().await.unwrap();
}
