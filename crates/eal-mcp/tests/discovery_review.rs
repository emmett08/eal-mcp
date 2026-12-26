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
        if request.get("source").is_none()
            && request["operation"]
                .as_str()
                .and_then(eal_mcp::operations::operation_fields)
                .is_some_and(|fields| fields.required.contains(&"source"))
        {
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
fn an_assessment_without_a_collection_has_no_observation_identity() {
    let case = Case::new("no_collection");
    let assessment = case.call(json!({"operation":"reason", "context":{}, "now":NOW}));
    let review = case.review(&assessment, "diagnosis", &["override"]);
    assert!(review["collection_id"].is_null());
    assert!(review["evidence"]["override"]["provenance"].is_null());
    assert_eq!(review["missing_provenance"], json!(["override"]));
    assert_eq!(review["evidence_coverage"], "open");
}

#[test]
fn a_constant_can_support_a_calculation_but_cannot_document_an_inspection() {
    let case = Case::new("constant");
    fs::write(case.0.join("tools.toml"), "[tools]\n").unwrap();
    let source = r#"language "EAL/4"
environment local {
    require true
}
context environment local, max_age 3600, kind calculation {
    evidence upstream_check {
        input {}
        derive object("checked", true)
        require checked == true
    }
    reasoning use_result {
        method "structured/1"
        rationale "Use the declared result."
    }
    claim inspected {
        statement "The deployed upstream source was inspected."
    }
    argument infer = [evidence upstream_check] via use_result => inspected
}"#;
    let result =
        case.call(json!({"operation":"execute","source":source,"context":{},"claim":"inspected"}));
    let report = case.call(json!({"operation":"review_discovery","source":source,"claim":"inspected",
        "assessment_id":result["assessment"]["assessment_id"],"required_evidence":["upstream_check"]}));
    assert_eq!(report["claim_status"], "supported");
    assert_eq!(report["evidence"]["upstream_check"]["requirements"], "met");
    assert_eq!(report["unresolved_evidence"], json!([]));
    assert_eq!(report["missing_provenance"], json!(["upstream_check"]));
    assert_eq!(report["evidence_coverage"], "open");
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

    case.change("override.json", "/value/used_override", json!(true));
    case.change(
        "override.json",
        "/value/selected_source",
        json!("configured"),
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
    assert_eq!(report["collection_id"], full["collection_id"]);
    let receipt = &report["evidence"]["deployment"]["provenance"];
    assert_eq!(receipt["run_id"], full["evidence"]["deployment"]["run_id"]);
    for key in [
        "run_id",
        "input_digest",
        "data_digest",
        "tool_binding_digest",
        "collected_at",
    ] {
        assert!(
            receipt[key].as_str().is_some_and(|s| !s.is_empty()),
            "{key}"
        );
    }
    assert!(receipt.get("value").is_none());
    // A derived predicate can constrain attribution. Its parent supplies the observation.
    let derived = case.review(&full, "repair", &["wire_path"]);
    assert_eq!(derived["missing_provenance"], json!(["wire_path"]));
    assert_eq!(derived["evidence_coverage"], "open");
    assert_eq!(
        case.review(&full, "repair", &["override"])["evidence_coverage"],
        "covered"
    );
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

fn case_with_reviewer(name: &str) -> Case {
    let case = Case::new(name);
    let registry = case.0.join("tools.toml");
    fs::OpenOptions::new()
        .append(true)
        .open(registry)
        .unwrap()
        .write_all(
            br#"
[tools.review_reader]
kind = "json_file"
version = "1"
path = "review.json"
"#,
        )
        .unwrap();
    case
}

fn review_challenge(expected: &str) -> String {
    format!(
        r#"{SOURCE}
tool review_reader {{
  version "1"
}}
context environment incident, max_age 3600, kind scoped_review {{
  evidence scaling_review {{
    tool review_reader
    input {{"criterion":"extra scaling","target":"decoder","scope":"T17"}}
    require verdict == "{expected}"
  }}
  objection scaling = [evidence scaling_review] -x> claim attribution
}}
"#
    )
}

fn write_review(case: &Case, verdict: &str) {
    let input = json!({"criterion":"extra scaling","target":"decoder","scope":"T17"});
    let review = json!({
        "observed_at":NOW, "context":{},
        "request":{"tool":"review_reader","tool_version":"1","input":input,"context":{}},
        "value":{"criterion":"extra scaling","target":"decoder","scope":"T17",
            "reviewer":"operator", "reviewed_at":NOW, "verdict":verdict,
            "reasons":["Examined the available scaling log for T17."]}
    });
    fs::write(case.0.join("review.json"), review.to_string()).unwrap();
}

fn assess_challenge(case: &Case, source: &str) -> (Value, Value) {
    let execution = case.call(json!({"operation":"execute","source":source,
        "context":{},"claim":"attribution","now":NOW}));
    let assessment = &execution["assessment"];
    // The challenge must be examined even when the independent minimum omits it.
    let report = case.call(json!({"operation":"review_discovery","source":source,
        "claim":"attribution","assessment_id":assessment["assessment_id"],
        "required_evidence":["deployment"]}));
    (assessment["evidence"]["scaling_review"].clone(), report)
}

#[test]
fn scoped_verdict_is_independent_of_predicate_truth_and_challenge_activity() {
    let case = case_with_reviewer("scoped_outcomes");
    let source = review_challenge("supported");
    for (verdict, requirements, challenge, coverage) in [
        ("supported", "met", "active", "covered"),
        ("rejected", "not_met", "inactive", "covered"),
        ("inconclusive", "not_met", "inactive", "open"),
    ] {
        write_review(&case, verdict);
        let (entry, report) = assess_challenge(&case, &source);
        let evidence = &report["evidence"]["scaling_review"];
        assert_eq!(entry["review_verdict"], verdict, "{entry}");
        assert_eq!(evidence["review_verdict"], verdict);
        assert_eq!(evidence["requirements"], requirements);
        assert_eq!(report["objections"]["scaling"]["status"], challenge);
        assert_eq!(report["evidence_coverage"], coverage);
        let gaps = if verdict == "inconclusive" {
            json!(["scaling_review"])
        } else {
            json!([])
        };
        assert_eq!(report["inconclusive_reviews"], gaps);
        if verdict == "inconclusive" {
            assert_eq!(report["claim_status"], "supported");
        }
    }
    // Even a true predicate about the review cannot settle its substantive question.
    write_review(&case, "inconclusive");
    let (_, report) = assess_challenge(&case, &review_challenge("inconclusive"));
    assert_eq!(report["evidence"]["scaling_review"]["requirements"], "met");
    assert_eq!(report["inconclusive_reviews"], json!(["scaling_review"]));
    assert_eq!(report["evidence_coverage"], "open");
}

#[test]
fn absent_stale_or_mismatched_reviews_cannot_supply_a_verdict() {
    let case = case_with_reviewer("scoped_admission");
    let source = review_challenge("supported");
    for (change, issue) in [
        (None, "tool_error"),
        (
            Some(("/value/reviewed_at", "2026-11-14T09:01:00Z")),
            "stale_observation",
        ),
        (Some(("/value/scope", "T18")), "invalid_observation"),
    ] {
        if let Some((pointer, value)) = change {
            write_review(&case, "rejected");
            case.change("review.json", pointer, json!(value));
        }
        let (entry, report) = assess_challenge(&case, &source);
        assert!(entry["review_verdict"].is_null(), "{entry}");
        let evidence = &report["evidence"]["scaling_review"];
        assert!(evidence["review_verdict"].is_null());
        assert_eq!(evidence["requirements"], "unresolved");
        assert!(
            evidence["availability_issues"]
                .as_array()
                .unwrap()
                .contains(&json!(issue)),
            "{evidence}"
        );
        assert_eq!(report["unresolved_evidence"], json!(["scaling_review"]));
        assert_eq!(report["inconclusive_reviews"], json!([]));
        assert_eq!(report["evidence_coverage"], "open");
    }
}

#[test]
fn an_unusable_rival_test_cannot_be_counted_as_a_negative_result() {
    let case = Case::new("rival_method");
    let source = format!(
        r#"{SOURCE}
context environment incident, max_age 3600, kind sample {{
  evidence rival_sample {{
    input {{"result":null}}
    bind "/result" from override "/sample"
    derive result
    require true == true
  }}
  reasoning rival_test {{
    method "inductive/1"
    rationale "Check the lower confidence bound for the rival's frequency."
  }}
  claim rival {{
    statement "The lower bound exceeds 0.8."
    proposition {{
      subject "rival"
      quantity "probability"
      unit "1"
      scope "T17"
      valid_from "2026-01-01T00:00:00Z"
      valid_until "2030-01-01T00:00:00Z"
      query {{"confidence":0.95}}
      result lower > 0.8
    }}
  }}
  argument assess_rival = [evidence rival_sample] via rival_test => rival binding rival_sample
  objection alternate = [premises rival] -x> claim attribution
}}
"#
    );
    let trace = case.0.join("override.json");
    let mut record: Value = serde_json::from_slice(&fs::read(&trace).unwrap()).unwrap();
    let check = |source: &str| {
        let execution = case.call(json!({"operation":"execute", "source":source,
            "context":{},"claim":"repair","now":NOW}));
        let report = case.call(json!({"operation":"review_discovery", "source":source,
            "claim":"repair","assessment_id":execution["assessment"]["assessment_id"],
            "required_evidence":["override"]}));
        assert_eq!(report["assessment_complete"], true);
        assert_eq!(report["claim_status"], "supported");
        assert_eq!(report["objections"]["alternate"]["status"], "inactive");
        assert_eq!(report["unresolved_evidence"], json!([]));
        report
    };
    record["value"]["sample"] = json!({"successes":2});
    fs::write(&trace, record.to_string()).unwrap();
    let invalid = check(&source);
    assert_eq!(
        invalid["arguments"]["assess_rival"]["method_issue"],
        "unusable_method"
    );
    assert_eq!(invalid["unresolved_methods"], json!(["assess_rival"]));
    assert_eq!(invalid["evidence_coverage"], "open");

    record["value"]["sample"]["trials"] = json!(100);
    fs::write(&trace, record.to_string()).unwrap();
    let negative = check(&source);
    assert_eq!(
        negative["arguments"]["assess_rival"]["binding_holds"],
        false
    );
    assert_eq!(negative["unresolved_methods"], json!([]));
    assert_eq!(negative["evidence_coverage"], "covered");

    // A method predicate can fail separately from the bound proposition.
    let with_test = |predicate: &str| {
        source.replace(
            r#"method "inductive/1""#,
            &format!("method \"inductive/1\"\n    require {predicate}"),
        )
    };
    let undecidable = check(&with_test("lower / (lower - lower) > 0.8"));
    assert_eq!(
        undecidable["arguments"]["assess_rival"]["method_issue"],
        "unresolved_method_predicate"
    );
    assert_eq!(undecidable["evidence_coverage"], "open");
    assert_eq!(
        check(&with_test("lower > 0.8"))["evidence_coverage"],
        "covered"
    );
}

#[test]
fn authored_classifications_survive_operator_discovery_and_stored_assessment() {
    let case = Case::new("classifications");
    let guide = case.call(json!({"operation":"describe"}));
    assert_eq!(guide["languages"], json!(["EAL/4"]));
    assert_eq!(
        guide["reasoning_modes"]["values"],
        json!(eal_core::ReasoningMode::ALL)
    );
    assert_eq!(
        guide["objection_roles"]["values"],
        json!(eal_core::ObjectionRole::ALL)
    );
    assert_eq!(
        guide["reasoning_modes"]["method_constraints"]["finite_probability/1"],
        "probabilistic"
    );
    assert!(
        guide["reasoning_modes"]["method_constraints"]
            .get("structured/1")
            .is_none()
    );
    assert_eq!(
        guide["objection_roles"]["target_kinds"]["rebuttal"],
        json!(["claim"])
    );

    let source = SOURCE
        .replace(
            "reasoning reproduce_delay {",
            "reasoning reproduce_delay : abductive {",
        )
        .replace(
            "reasoning trace_selection {",
            "reasoning trace_selection : causal {",
        )
        .replace("objection bypass =", "objection bypass : undercutter =");
    let formatted = case.call(json!({"operation":"format","source":source}));
    let text = formatted["source"].as_str().unwrap();
    assert!(text.contains("reasoning reproduce_delay : abductive"));
    assert!(text.contains("objection bypass : undercutter"));
    for (invalid, code) in [
        (
            source.replace(": undercutter", ": rebuttal"),
            "objection_role_target",
        ),
        (
            source.replacen("structured/1", "inductive/1", 1),
            "reasoning_mode_mismatch",
        ),
        (
            source.replace(": abductive", ": guessing"),
            "UNKNOWN_REASONING_MODE",
        ),
        (
            source.replace(": undercutter", ": challenge"),
            "UNKNOWN_OBJECTION_ROLE",
        ),
    ] {
        let errors = case.call(json!({"operation":"validate","source":invalid}));
        assert_eq!(errors["valid"], false);
        assert!(
            errors["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["code"] == code && d["span"]["line"].is_number()),
            "{errors}"
        );
    }
    let plan = case.call(json!({"operation":"plan","source":source,"claim":"diagnosis"}));
    let original = case.call(json!({"operation":"plan","claim":"diagnosis"}));
    assert!(original.get("reasoning_modes").is_none());
    assert!(original.get("objection_roles").is_none());
    assert_eq!(plan["dependencies"], original["dependencies"]);
    assert_eq!(
        plan["reasoning_modes"],
        json!({"reproduce_delay":"abductive"})
    );
    assert_eq!(plan["objection_roles"], json!({"bypass":"undercutter"}));

    let result = case.call(
        json!({"operation":"execute","source":source,"context":{},"claim":"diagnosis","now":NOW}),
    );
    let assessment = &result["assessment"];
    let id = &assessment["assessment_id"];
    assert_eq!(
        assessment["reasoning"]["reproduce_delay"]["mode"],
        "abductive"
    );
    assert_eq!(assessment["objections"]["bypass"]["role"], "undercutter");
    let review = case.call(json!({"operation":"review_discovery","assessment_id":id,
        "source":source,"claim":"diagnosis","required_evidence":["override"]}));
    assert_eq!(review["reasoning"]["reproduce_delay"]["mode"], "abductive");
    assert_eq!(review["objections"]["bypass"]["role"], "undercutter");
    let packet = case.call(json!({"operation":"packet","assessment_id":id,"claim":"diagnosis"}));
    let route = &packet["arguments"]["reproduce"];
    assert_eq!(route["reasoning_mode"], "abductive");
    assert_eq!(route["method_result"]["method"], "structured/1");
    assert_eq!(
        route["method_result"]["outputs"]["mechanically_proved"],
        false
    );
    assert_eq!(packet["objections"]["bypass"]["role"], "undercutter");
    assert_eq!(packet["objections"]["bypass"]["status"], "inactive");
}
