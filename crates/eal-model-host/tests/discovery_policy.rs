use eal_model_host::{
    contract::{Catalogue, HostState},
    policy::{Action, decode_action, decode_discovery_action, messages_for, summary},
};
use serde_json::{Value, json};

fn project(review: Value) -> Value {
    let view = summary(&json!({"structuredContent":review}), "eal_review_discovery");
    assert!(view.to_string().len() <= 3000);
    view
}

#[test]
fn open_route_survives_many_unrelated_entries_without_disclosing_payloads() {
    let mut report = json!({
        "assessment_id":"assessed", "collection_id":"collected", "claim":"repair",
        "claim_status":"supported","assessment_complete":true,"evidence_coverage":"open",
        "unresolved_evidence":["trace","trace2"],"inconclusive_reviews":["trace"],
        "missing_provenance":["source_check"],
        "evidence":{"trace":{"requirements":"unresolved","review_verdict":"inconclusive",
            "availability_issues":["missing_observation"],"depends_on":["upstream"],
            "raw":"private data"}},
        "assumptions":{"same_version":{"validation":"trace","time_status":"current"}},
        "reasoning":{"warrant":{"method":"structured/1","backing":["trace"]}},
        "arguments":{"rival":{"assumptions":["same_version"],"reasoning":"warrant",
            "method_status":"not_run","conclusion":"other_cause"}},
        "objections":{"challenge":{"premises":["other_cause"],"target":"repair","status":"inactive"}}
    });
    for group in [
        "evidence",
        "assumptions",
        "reasoning",
        "arguments",
        "objections",
    ] {
        for i in 0..100 {
            report[group][format!("a{i}")] = json!({"status":"irrelevant"});
        }
    }
    let view = project(report);
    assert_eq!(view["gap_counts"]["unresolved_evidence"], 2);
    assert_eq!(view["missing_provenance"][0], "source_check");
    assert_eq!(view["collection_id"], "collected");
    assert_eq!(
        view["evidence"]["trace"]["availability_issues"][0],
        "missing_observation"
    );
    assert_eq!(view["evidence"]["trace"]["depends_on"][0], "upstream");
    assert_eq!(view["evidence"]["trace"]["review_verdict"], "inconclusive");
    assert_eq!(view["assumptions"]["same_version"]["validation"], "trace");
    assert_eq!(view["arguments"]["rival"]["method_status"], "not_run");
    assert_eq!(view["reasoning"]["warrant"]["backing"][0], "trace");
    assert_eq!(view["objections"]["challenge"]["target"], "repair");
    assert_eq!(
        view["operator_full_report"],
        "run.calls[].response.structuredContent"
    );
    assert!(!view.to_string().contains("private data"));
}

#[test]
fn a_method_gap_identifies_the_argument_and_affected_objection() {
    let mut report = json!({
        "evidence_coverage":"open", "unresolved_methods":["rival"],
        "arguments":{"rival":{"conclusion":"other","reasoning":"sample","method_issue":"invalid_input"}},
        "reasoning":{"sample":{"method":"inductive/1"}},
        "objections":{"challenge":{"premises":["other"],"target":"repair"}}
    });
    for group in ["arguments", "reasoning", "objections"] {
        for i in 0..50 {
            report[group][format!("a{i}")] = json!({"status":"unrelated"});
        }
    }
    let view = project(report);
    assert_eq!(view["gap_counts"]["unresolved_methods"], 1);
    assert_eq!(view["unresolved_methods"][0], "rival");
    assert_eq!(view["arguments"]["rival"]["method_issue"], "invalid_input");
    assert_eq!(view["reasoning"]["sample"]["method"], "inductive/1");
    assert_eq!(view["objections"]["challenge"]["target"], "repair");
}

#[test]
fn oversized_names_are_explicit_prefixes_and_counts_survive_escaping() {
    let mut report = json!({"claim_status":"supported","evidence_coverage":"open"});
    for key in [
        "unresolved_evidence",
        "unresolved_methods",
        "missing_provenance",
        "inconclusive_reviews",
        "disconnected_evidence",
        "undeclared_evidence",
    ] {
        report[key] = json!([format!("α{}", "\n".repeat(4000)), "another"]);
    }
    let view = project(report);
    assert_eq!(view["gap_counts"]["undeclared_evidence"], 2);
    assert!(
        view["gap_prefixes"]["undeclared_evidence"]
            .as_str()
            .unwrap()
            .starts_with('α')
    );
    assert!(view.get("undeclared_evidence").is_none());
    assert_eq!(view["evidence_coverage"], "open");
}

#[test]
fn only_discovery_requires_an_explicit_handoff_and_explains_the_option_to_retry() {
    let tools = Catalogue::new();
    let mut state = HostState::new();
    state.insert("source".into(), json!("private source"));
    state.insert("context".into(), json!({"secret":"private context"}));
    let short = r#"{"stop":"unavailable"}"#;
    assert!(decode_action(short, &tools, &state).is_ok());
    assert!(decode_discovery_action(short, &tools, &state).is_err());
    for reason in ["failed", "unavailable"] {
        let mut stop = json!({"stop":reason,"question":"Which revision ran?",
            "attempted":"No collector offered","blocker":"Need deployment access"});
        assert!(matches!(
            decode_discovery_action(&stop.to_string(), &tools, &state),
            Ok(Action::Stop { .. })
        ));
        assert!(decode_action(&stop.to_string(), &tools, &state).is_err());
        stop["attempted"] = json!(" ");
        assert!(decode_discovery_action(&stop.to_string(), &tools, &state).is_err());
    }
    state.insert("required_evidence".into(), json!(["long_name".repeat(100)]));
    for retry in [false, true] {
        let task = json!({"request":"diagnose","requires_discovery_review":true,"allow_discovery_retry":retry});
        let prompt = messages_for(&task, &tools, &state, &[]).unwrap();
        let text = prompt[0]["content"].as_str().unwrap();
        let user = prompt[1]["content"].as_str().unwrap();
        assert!(!user.contains("long_name"));
        assert!(!user.contains("private"));
        assert!(text.contains("blocker"));
        assert_eq!(text.contains("retry_available"), retry);
        assert!(!text.contains("private"));
    }
}
