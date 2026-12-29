//! End-to-end durable service operations with imported synthetic observations.
#![cfg(unix)]
use eal_core::{ExecutionLimits, methods::default_registry};
use eal_runtime::{
    methods::{MethodExecutor, WorkerCommand},
    process::Supervisor,
    scheduler::CollectionScheduler,
    service::{FormalOptions, ReasoningService, ServiceConfig},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf, time::Duration};

const SOURCE: &str = "language \"EAL/4\"\nenvironment lab {\n require true\n}\ntool runner {\n version \"1\"\n}\nevidence observed {\n tool runner\n kind test\n environment lab\n max_age 60\n input {}\n require passed == true\n}\nreasoning method {\n method \"structured/1\"\n rationale \"A passing synthetic test supports this bounded claim.\"\n}\nclaim working {\n statement \"The synthetic test passed.\"\n environment lab\n}\nargument support = [evidence observed] via method => working\n";
const NOW: &str = "2026-09-23T12:00:00Z";

struct Workspace(PathBuf);
impl Workspace {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("eal-service-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&path).unwrap();
        let workspace = Self(path);
        workspace.write(
            "tools.toml",
            "[tools.runner]\nkind = 'json_file'\nversion = '1'\npath = 'observation.json'\n",
        );
        workspace.write(
            "observation.json",
            &json!({"observed_at":NOW,"context":{},
            "request":{"tool":"runner","tool_version":"1","input":{},"context":{}},
            "value":{"passed":true}})
            .to_string(),
        );
        workspace
    }
    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(name), text).unwrap();
    }
    fn service(&self) -> ReasoningService {
        let supervisor = Supervisor::new(companion::path());
        let worker = WorkerCommand::new(
            vec![env!("CARGO_BIN_EXE_eal-method-worker").into()],
            BTreeMap::new(),
            self.0.clone(),
        )
        .unwrap();
        let executor = MethodExecutor::new(supervisor.clone(), worker).unwrap();
        ReasoningService::new(ServiceConfig {
            workspace: self.0.clone(),
            registry_path: Some(self.0.join("tools.toml")),
            database_path: None,
            method_registry: default_registry().clone(),
            method_executor: Some(executor),
            scheduler: CollectionScheduler::default(),
            supervisor,
            limits: ExecutionLimits::default(),
            lease_timeout: Duration::from_secs(1),
        })
        .unwrap()
    }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn collection(service: &ReasoningService) -> Value {
    service.collect(SOURCE, &json!({}), None).unwrap()
}

#[test]
fn imported_time_is_preserved_across_collection_reopen_assessment_and_explanation() {
    let workspace = Workspace::new();
    let service = workspace.service();
    assert_eq!(service.validate(SOURCE)["valid"], true);
    assert_eq!(
        service.plan(SOURCE, "working").unwrap()["evidence_ids"],
        json!(["observed"])
    );
    let collection = collection(&service);
    let record = &collection["records"]["observed"];
    assert_eq!(record["status"], "ok");
    assert_eq!(record["collected_at"], NOW);
    assert!(record.get("stdout").is_none());
    assert!(record.get("stderr").is_none());
    assert!(record["stdout_bytes"].as_u64().unwrap() > 0);
    let id = collection["collection_id"].as_str().unwrap();
    let assessment = service
        .reason(SOURCE, &json!({}), Some(id), Some(NOW))
        .unwrap();
    assert_eq!(assessment["claims"]["working"]["status"], "supported");
    let assessment_id = assessment["assessment_id"].as_str().unwrap();
    let reopened = workspace.service();
    assert_eq!(reopened.explain(assessment_id, None).unwrap(), assessment);
    assert_eq!(
        reopened.explain(assessment_id, Some("working")).unwrap()["result"],
        assessment["claims"]["working"]
    );
    let stale = reopened
        .reason(SOURCE, &json!({}), Some(id), Some("2026-09-23T12:01:01Z"))
        .unwrap();
    assert_eq!(stale["evidence"]["observed"]["status"], "unavailable");
    assert_ne!(stale["claims"]["working"]["status"], "supported");
}

#[test]
fn durable_collections_require_exact_source_context_and_current_binding() {
    let workspace = Workspace::new();
    let service = workspace.service();
    let collection = collection(&service);
    let id = collection["collection_id"].as_str().unwrap();
    assert!(
        service
            .reason(
                &format!("{SOURCE}// changed\n"),
                &json!({}),
                Some(id),
                Some(NOW)
            )
            .unwrap_err()
            .contains("source")
    );
    assert!(
        service
            .reason(SOURCE, &json!({"changed":true}), Some(id), Some(NOW))
            .unwrap_err()
            .contains("context")
    );
    workspace.write(
        "tools.toml",
        "[tools.runner]\nkind = 'json_file'\nversion = '1'\npath = 'other.json'\n",
    );
    let assessment = service
        .reason(SOURCE, &json!({}), Some(id), Some(NOW))
        .unwrap();
    assert_eq!(assessment["evidence"]["observed"]["status"], "unavailable");
    assert!(
        assessment["evidence"]["observed"]["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|reason| reason.as_str().unwrap().contains("binding"))
    );
}

#[test]
fn stored_collection_compiles_and_solves_through_the_native_worker() {
    let workspace = Workspace::new();
    let service = workspace.service();
    let collection = collection(&service);
    let mut options = FormalOptions::new("working");
    options.now = Some(NOW);
    let result = service
        .compile_aspic(
            SOURCE,
            &json!({}),
            collection["collection_id"].as_str().unwrap(),
            options,
        )
        .unwrap();
    assert_eq!(result["authored_claim_status"], "supported");
    assert_eq!(result["claim_status"], "supported");
    assert_eq!(result["formal"]["query_status"], "accepted");
    assert_eq!(result["collection_id"], collection["collection_id"]);
}

#[test]
fn unselected_invalid_names_and_import_escapes_fail_before_observation_writes() {
    let workspace = Workspace::new();
    let service = workspace.service();
    assert!(
        service
            .collect(SOURCE, &json!({}), Some(&["absent".into()]))
            .is_err()
    );
    assert!(
        service
            .store()
            .list(Some("observation"), 50)
            .unwrap()
            .is_empty()
    );
    assert!(
        service
            .parse("language \"EAL/4\"\nimport \"../outside.eal\" as outside\n")
            .is_err()
    );
    assert!(service.reason(SOURCE, &json!([]), None, Some(NOW)).is_err());
}

#[path = "common/companion.rs"]
mod companion;

#[test]
fn revision_advice_tracks_the_assessed_import_and_pattern_application() {
    let workspace = Workspace::new();
    let source = "language \"EAL/4\"\nimport \"sensor.eal\" as sensor\n";
    let imported = SOURCE.replace(
        "argument support = [evidence observed] via method => working",
        "pattern check(c: claim, r: reasoning, e: evidence) = [evidence e] via r => c\napply support = check(c=working, r=method, e=observed)",
    ) + "evidence independent {\n tool runner\n kind test\n environment lab\n max_age 60\n input {}\n require passed == false\n}\n";
    workspace.write("sensor.eal", &imported);
    workspace.write(
        "tools.toml",
        "[tools.'sensor.runner']\nkind = 'json_file'\nversion = '1'\npath = 'observation.json'\n",
    );
    workspace.write(
        "observation.json",
        &json!({"observed_at":NOW,"context":{},
        "request":{"tool":"sensor.runner","tool_version":"1","input":{},"context":{}},
        "value":{"passed":true}})
        .to_string(),
    );
    let service = workspace.service();
    let collection = service.collect(source, &json!({}), None).unwrap();
    let run = service
        .reason(
            source,
            &json!({}),
            collection["collection_id"].as_str(),
            Some(NOW),
        )
        .unwrap();
    let id = run["assessment_id"].as_str().unwrap();
    let conditions = vec![vec!["sensor.independent".into()]];
    let advise = || service.suggest_revisions(source, "sensor.working", id, &[], &conditions, 20);
    let first = advise().unwrap();
    let item = &first["suggestions"][0];
    assert_eq!(item["rule"], "required_condition_bypassed", "{first}");
    assert_eq!(item["target"]["id"], "sensor.support");
    let location = &item["target"]["location"];
    assert_eq!(location["file"], "sensor.eal", "{location}");
    assert_eq!(location["generated"], true);
    assert_eq!(location["origin"]["application"], "sensor.support");
    assert_eq!(
        location["line"],
        imported
            .lines()
            .position(|s| s.starts_with("apply support"))
            .unwrap()
            + 1
    );
    assert_eq!(first["condition_results"]["sensor.independent"], "not_met");
    assert_eq!(first["evidence_coverage"], "no_inventory");
    assert_eq!(first["collection_id"], collection["collection_id"]);
    assert_eq!(first["assessed_at"], run["assessed_at"]);
    // An old result is stable if a newer collection appears or its files disappear.
    service.collect(source, &json!({}), None).unwrap();
    std::fs::remove_file(workspace.0.join("observation.json")).unwrap();
    assert_eq!(first, advise().unwrap());
    workspace.write("sensor.eal", &(imported + "// changed\n"));
    assert!(advise().is_err());
}

#[test]
fn revision_limits_distinguish_truncated_advice_from_incomplete_analysis() {
    let workspace = Workspace::new();
    let service = workspace.service();
    let run = service.reason(SOURCE, &json!({}), None, Some(NOW)).unwrap();
    let id = run["assessment_id"].as_str().unwrap();
    let inventory = vec!["working".into(), "missing".into(), "missing".into()];
    let advise = |max| service.suggest_revisions(SOURCE, "working", id, &inventory, &[], max);
    let full = advise(100).unwrap();
    let short = advise(1).unwrap();
    let items = full["suggestions"].as_array().unwrap();
    assert!(items.len() > 1);
    assert_eq!(short["suggestions"], json!([items[0]]));
    assert_eq!(short["omitted_suggestions"], items.len() - 1);
    assert_eq!(short["suggestions_complete"], false);
    assert_eq!(short["analysis_complete"], true);
    assert_eq!(full["suggestions_complete"], true);
    assert_eq!(full["collection_id"], Value::Null);
    assert_eq!(full["required_evidence"], json!(["missing", "working"]));
    assert_eq!(full["evidence_coverage"], "open");
    for item in items {
        if item["rule"] == "undeclared_evidence" {
            assert!(item["target"]["location"].is_null());
        }
    }
    assert!(advise(0).is_err());
    assert!(advise(101).is_err());
    for groups in [
        vec![vec![]],
        vec![vec!["working".into()]],
        vec![vec!["unknown".into()]],
    ] {
        assert!(
            service
                .suggest_revisions(SOURCE, "working", id, &[], &groups, 20)
                .is_err()
        );
    }
    assert!(
        service
            .review_discovery(SOURCE, "working", id, &[])
            .is_err()
    );
}

#[test]
fn plans_and_retained_explanations_preserve_qualifier_scope_and_evidence() {
    let workspace = Workspace::new();
    let service = workspace.service();
    let source = include_str!("../../../examples/qualifiers.eal");
    let plan = service.plan(source, "length").unwrap();
    assert_eq!(plan["evidence_ids"], json!(["reading", "calibration"]));
    assert_eq!(plan["qualifiers"]["Q1"]["definitions"], json!(["range"]));
    let assess = |text: &str| {
        let collection = service.collect_claim(text, &json!({}), "length").unwrap();
        let id = collection["collection_id"].as_str().unwrap();
        let at = collection["records"]["calibration"]["collected_at"]
            .as_str()
            .unwrap();
        service
            .reason(text, &json!({}), Some(id), Some(at))
            .unwrap()
    };
    let result = assess(source);
    let id = result["assessment_id"].as_str().unwrap();
    let explanation = workspace.service().explain(id, Some("length")).unwrap();
    assert_eq!(explanation["qualifiers"]["Q1"]["status"], "satisfied");
    assert_eq!(explanation["qualifiers"]["Q2"]["status"], "declared");
    assert_eq!(explanation["result"]["qualifiers"], json!(["Q2"]));
    let report = service
        .review_discovery(source, "length", id, &["calibration".into()])
        .unwrap();
    assert_eq!(report["qualifiers"], explanation["qualifiers"]);
    let changed = source.replace("\"covered\":true", "\"covered\":false");
    let result = assess(&changed);
    assert_eq!(result["claims"]["length"]["status"], "unsupported");
    assert_eq!(
        result["qualifiers"]["Q1"]["unavailable_evidence"],
        json!(["calibration"])
    );
}
