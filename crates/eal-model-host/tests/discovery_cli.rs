//! Failures outside the policy trace still leave a discovery handover.
use eal_model_host::host::failed_discovery_run;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn command(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_eal-model-host"));
    command.current_dir(dir).args([
        "run",
        "--task",
        "task.json",
        "--base",
        "absent-base",
        "--adapter",
        "absent-adapter",
        "--native-executable",
        "absent-native",
        "--workspace",
        "workspace",
        "--output",
        "out/report.json",
    ]);
    command
}

#[test]
fn discovery_setup_failures_preserve_the_error_and_never_replace_an_earlier_trace() {
    let task = json!({
        "requires_discovery_review":true,
        "request":"Assess repair",
        "state":{
            "claim":"repair","required_evidence":["trace"],"source":"private source",
            "context":{"secret":"private context"},"collection_id":"unverified",
            "assessment_id":"unverified"
        }
    });
    for (extra, cause, stage) in [
        (vec![], "pinned base model", "load_model"),
        (vec!["--max-steps", "0"], "max-steps", "validate_task"),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        fs::write(dir.join("task.json"), task.to_string()).unwrap();
        let mut command = command(dir);
        let result = command.args(extra).output().unwrap();
        assert!(!result.status.success());
        let summary: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(summary["status"], "failed");
        assert_eq!(summary["stop"], "setup_error");
        let path = dir.join("out/report.json");
        let bytes = fs::read(&path).unwrap();
        let recorded: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(recorded["status"], "failed");
        assert!(recorded["error"].as_str().unwrap().contains(cause));
        let run = &recorded["run"];
        assert_eq!(run["stop"], "setup_error");
        assert_eq!(run["tool_dispatches"], 0);
        assert!(run.get("accepted_review").is_none());
        let handoff = &run["handoff"];
        assert_eq!(handoff["origin"], "host");
        assert_eq!(handoff["claim"], "repair");
        assert_eq!(handoff["required_evidence"], json!(["trace"]));
        assert_eq!(handoff["stop"], "setup_error");
        assert_eq!(handoff["stage"], stage);
        assert!(
            handoff["next_steps"]
                .as_array()
                .is_some_and(|s| !s.is_empty())
        );
        assert!(!handoff.to_string().contains("private"));
        assert!(handoff["collection_id"].is_null());
        assert!(handoff["assessment"].is_null());
        assert!(!dir.join("workspace").exists());
        let repeated = command.output().unwrap();
        assert!(!repeated.status.success());
        assert!(String::from_utf8_lossy(&repeated.stderr).contains("output must be a new file"));
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn only_readable_discovery_tasks_reserve_a_trace_for_invalid_input() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let mut command = command(dir);
    let path = dir.join("out/report.json");
    fs::write(dir.join("task.json"), b"{").unwrap();
    assert!(!command.output().unwrap().status.success());
    assert!(!path.exists());
    for discovery in [false, true] {
        fs::write(
            dir.join("task.json"),
            json!({"requires_discovery_review":discovery}).to_string(),
        )
        .unwrap();
        assert!(!command.output().unwrap().status.success());
        assert_eq!(path.exists(), discovery);
    }
    let report: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(report["run"]["handoff"]["origin"], "host");
    assert!(report["run"]["handoff"]["claim"].is_null());
}

#[test]
fn dispatches_without_a_policy_trace_require_checking_effects_before_replay() {
    let task = json!({"requires_discovery_review":true,"state":{"claim":"repair"}});
    let run = failed_discovery_run(&task, "policy_error", "run_policy", 2);
    assert_eq!(run["tool_dispatches"], 2);
    assert_eq!(run["calls"], json!([]));
    assert!(run.get("accepted_review").is_none());
    let handoff = &run["handoff"];
    assert!(handoff["findings"].is_null());
    assert!(
        handoff["next_steps"][0]
            .as_str()
            .unwrap()
            .contains("uncertain")
    );
}
