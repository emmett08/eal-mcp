//! Exercise the actual text host, operator MCP server and retained assessments.
#![cfg(unix)]
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const NOW: &str = "2026-11-15T09:01:00Z";
const SOURCE: &str = include_str!("../../../examples/executable/root-cause/case.eal");

struct Case(PathBuf);
impl Case {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("eal-discovery-{}-{name}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let source =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/executable/root-cause");
        for entry in fs::read_dir(source).unwrap() {
            let entry = entry.unwrap();
            if matches!(
                entry.path().extension().and_then(|v| v.to_str()),
                Some("json" | "toml")
            ) {
                fs::copy(entry.path(), path.join(entry.file_name())).unwrap();
            }
        }
        Self(path)
    }

    fn change(&self, file: &str, pointer: &str, value: Value) {
        let path = self.0.join(file);
        let mut record: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        *record.pointer_mut(pointer).unwrap() = value;
        fs::write(path, record.to_string()).unwrap();
    }

    fn send(&self, mut request: Value) -> Value {
        if request.get("source").is_none() {
            request["source"] = json!(SOURCE);
        }
        let mut child = Command::new(env!("CARGO_BIN_EXE_eal-host"))
            .current_dir(&self.0)
            .args(["--workspace", ".", "--registry", "tools.toml"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(request.to_string().as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        serde_json::from_slice(&output.stdout).unwrap()
    }

    fn call(&self, request: Value) -> Value {
        let response = self.send(request);
        assert_eq!(response["is_error"], false, "{response}");
        response["result"].clone()
    }

    fn execute(&self, claim: &str) -> Value {
        self.call(json!({"operation":"execute", "context":{}, "claim":claim, "now":NOW}))["assessment"].clone()
    }

    fn review(&self, assessment: &Value, claim: &str, required: &[&str]) -> Value {
        self.call(json!({"operation":"review_discovery", "claim":claim,
            "assessment_id":assessment["assessment_id"], "required_evidence":required}))
    }
}
impl Drop for Case {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_missing_test_a_negative_and_a_supported_rival_have_distinct_outcomes() {
    let case = Case::new("rival");
    let partial = case.call(json!({"operation":"collect","context":{},
        "evidence_ids":["deployment","specification","replay"]}));
    let first = case.call(json!({"operation":"reason","context":{}, "now":NOW,
        "collection_id":partial["collection_id"]}));
    // Even a caller who asks only about the replay must see the untested rival.
    let missing = case.review(&first, "diagnosis", &["replay"]);
    assert_eq!(missing["assessment_complete"], true);
    assert_eq!(missing["claim_status"], "supported");
    assert_eq!(missing["objections"]["bypass"]["status"], "inactive");
    assert_eq!(
        missing["arguments"]["configured"]["method_status"],
        "not_run"
    );
    assert_eq!(missing["evidence_coverage"], "open");
    assert_eq!(missing["unresolved_evidence"], json!(["override"]));
    assert_eq!(
        missing["evidence"]["override"]["availability_issues"],
        json!(["missing_observation"])
    );
    assert_ne!(first["claims"]["attribution"]["status"], "supported");

    let second = case.execute("diagnosis");
    let negative = case.review(&second, "diagnosis", &["override"]);
    assert_eq!(negative["claim_status"], "supported");
    assert_eq!(negative["objections"]["bypass"]["status"], "inactive");
    assert_eq!(negative["evidence_coverage"], "covered");
    assert_eq!(negative["evidence"]["override"]["requirements"], "not_met");
    assert_eq!(
        negative["assumptions"]["matching_builds"]["validation"],
        "deployment"
    );
    assert_eq!(
        negative["reasoning"]["reproduce_delay"]["backing"],
        json!(["specification"])
    );
    assert!(negative["evidence"].get("regression").is_none());

    case.change(
        "override.json",
        "/value",
        json!({"used_override":true,"selected_source":"configured","decoded_ms":1500000}),
    );
    let third = case.execute("repair");
    let rival = case.review(&third, "diagnosis", &["override"]);
    assert_eq!(rival["claim_status"], "contested");
    assert_eq!(rival["objections"]["bypass"]["status"], "active");
    assert_eq!(
        rival["arguments"]["configured"]["method_status"],
        "supported"
    );
    assert_eq!(rival["evidence_coverage"], "covered");
    assert_ne!(third["claims"]["repair"]["status"], "supported");
    assert_eq!(case.review(&first, "diagnosis", &["replay"]), missing);
}

#[test]
fn an_independent_list_exposes_omissions_and_a_different_source_is_rejected() {
    let case = Case::new("scope");
    let full = case.execute("repair");
    let report = case.review(&full, "repair", &["regression", "deployment"]);
    assert_eq!(report["claim_status"], "supported");
    assert_eq!(report["evidence_coverage"], "covered");
    assert_eq!(
        report["evidence"]["wire_path"]["depends_on"],
        json!(["override"])
    );
    assert_eq!(report["context_fingerprint"], full["context_fingerprint"]);
    let gaps = case.review(&full, "diagnosis", &["regression", "upstream_history"]);
    assert_eq!(gaps["evidence_coverage"], "open");
    assert_eq!(gaps["undeclared_evidence"], json!(["upstream_history"]));
    assert_eq!(gaps["disconnected_evidence"], json!(["regression"]));
    assert_eq!(gaps["unresolved_evidence"], json!([]));
    let mismatch = case.send(
        json!({"operation":"review_discovery","source":format!("{SOURCE}\n"),
        "claim":"repair","required_evidence":["deployment"],"assessment_id":full["assessment_id"]}),
    );
    assert_eq!(mismatch["is_error"], true);
}

#[test]
fn attribution_and_repair_have_separate_failure_conditions() {
    let case = Case::new("repair");
    case.change("regression.json", "/value/candidate_ms", json!(1));
    let report = case.review(&case.execute("repair"), "repair", &["regression"]);
    assert_eq!(report["claims"]["attribution"], "supported");
    assert_eq!(report["claim_status"], "unsupported");
    assert_eq!(report["evidence_coverage"], "covered");
    assert_eq!(report["evidence"]["regression"]["requirements"], "not_met");

    case.change("deployment.json", "/value/client", json!("other"));
    let report = case.review(&case.execute("attribution"), "attribution", &["deployment"]);
    assert_eq!(
        report["assumptions"]["matching_builds"]["status"],
        "unsupported"
    );
    assert_ne!(report["claim_status"], "supported");
}

#[test]
fn stale_or_unreadable_checks_keep_discovery_open() {
    let case = Case::new("unavailable");
    case.change(
        "override.json",
        "/observed_at",
        json!("2026-11-14T09:00:00Z"),
    );
    let stale = case.review(&case.execute("repair"), "repair", &["override"]);
    assert_eq!(stale["evidence_coverage"], "open");
    assert_eq!(
        stale["unresolved_evidence"],
        json!(["override", "wire_path"])
    );
    assert_eq!(
        stale["evidence"]["override"]["availability_issues"],
        json!(["stale_observation"])
    );
    case.change(
        "override.json",
        "/observed_at",
        json!("2026-11-15T09:00:00Z"),
    );
    case.change(
        "override.json",
        "/value",
        json!({"used_override":false,"selected_source":"other"}),
    );
    let mixed = case.review(&case.execute("repair"), "repair", &["override"]);
    assert_eq!(mixed["evidence"]["wire_path"]["requirements"], "unresolved");
    assert_eq!(
        mixed["evidence"]["wire_path"]["availability_issues"],
        json!(["predicate_not_met", "predicate_unresolved"])
    );
    assert_eq!(mixed["evidence_coverage"], "open");
    assert_ne!(mixed["claim_status"], "supported");
}
