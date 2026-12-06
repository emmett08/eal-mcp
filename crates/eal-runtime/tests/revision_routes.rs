//! Independent support, indirect requirements and adversarial route changes.
//! These synthetic calculations need no collectors or language model.
use eal_core::{ExecutionLimits, methods::default_registry};
use eal_runtime::{
    process::Supervisor,
    scheduler::CollectionScheduler,
    service::{ReasoningService, ServiceConfig},
};
use serde_json::{Value, json};
use std::time::Duration;

// Two alternatives to establish calibration. The second premise of release
// consumes the rejected reading as data without requiring its approval.
const SOURCE: &str = r#"language "EAL/4"
environment bench {
 require true
}
context environment bench, kind calculation, max_age 600 {
 evidence manual {
   input {}
   derive object("approved", true)
   require approved == true
 }
 evidence automatic {
   input {}
   derive object("approved", true)
   require approved == true
 }
 evidence rejected {
   input {}
   derive object("approved", false)
   require approved == true
 }
 evidence inspected {
   input {"result":null}
   bind "/result" from rejected ""
   derive result
   require approved == false
 }
 assumption manual_check {
   statement "Manual calibration applies."
   validate manual
 }
 reasoning certificate {
   method "structured/1"
   rationale "The automatic certificate establishes calibration."
   backing [automatic]
 }
 reasoning report {
   method "structured/1"
   rationale "Report the stated checks."
 }
 claim ready {
   statement "Calibration and inspection are complete."
 }
 claim calibrated {
   statement "Calibration was established."
 }
 claim examined {
   statement "A rejected reading was inspected."
 }
 argument combine = [premises calibrated, examined] via report => ready
 argument inspect = [evidence inspected] via report => examined
 argument by_hand = [assumptions manual_check] via report => calibrated
 argument by_machine = [evidence inspected] via certificate => calibrated
 objection challenge = [evidence rejected] -x> argument by_hand
}
"#;

fn advise(source: &str, groups: &[&[&str]]) -> Value {
    advise_with_limits(source, groups, ExecutionLimits::default())
}

fn advise_with_limits(source: &str, groups: &[&[&str]], limits: ExecutionLimits) -> Value {
    let dir = std::env::temp_dir().join(format!("eal-revisions-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    let service = ReasoningService::new(ServiceConfig {
        workspace: dir.clone(),
        registry_path: None,
        database_path: None,
        method_registry: default_registry().clone(),
        method_executor: None,
        scheduler: CollectionScheduler::default(),
        supervisor: Supervisor::new(dir.join("unused")),
        limits,
        lease_timeout: Duration::from_secs(1),
    })
    .unwrap();
    let run = service.execute(source, &json!({}), None, None).unwrap();
    assert_eq!(
        run["assessment"]["claims"]["ready"]["status"], "supported",
        "{run}"
    );
    let groups: Vec<Vec<String>> = groups
        .iter()
        .map(|g| g.iter().map(|id| id.to_string()).collect())
        .collect();
    let result = service
        .suggest_revisions(
            source,
            "ready",
            run["assessment"]["assessment_id"].as_str().unwrap(),
            &[],
            &groups,
            100,
        )
        .unwrap();
    drop(service);
    std::fs::remove_dir_all(dir).unwrap();
    result
}

fn bypasses(result: &Value) -> Vec<&Value> {
    result["suggestions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| {
            matches!(
                s["rule"].as_str(),
                Some("required_condition_bypassed" | "possible_condition_bypass")
            )
        })
        .collect()
}

#[test]
fn alternatives_via_assumption_and_backing_cover_the_group_but_not_two_separate_obligations() {
    // The second conjunct need not repeat what every route to the first establishes.
    let either = advise(SOURCE, &[&["manual", "automatic"], &["inspected"]]);
    assert!(bypasses(&either).is_empty(), "{either}");
    let both = advise(SOURCE, &[&["manual"], &["automatic"]]);
    let risks = bypasses(&both);
    assert_eq!(risks.len(), 2, "{both}");
    assert!(
        risks
            .iter()
            .all(|s| s["rule"] == "possible_condition_bypass" && s["basis"] == "structural")
    );
    for risk in risks {
        assert_eq!(risk["target"]["id"], "combine");
        let other = if risk["observed"]["alternatives"][0]["id"] == "manual" {
            "by_machine"
        } else {
            "by_hand"
        };
        let witness = risk["observed"]["witness_arguments"].as_array().unwrap();
        assert!(witness.contains(&json!(other)) && witness.contains(&json!("inspect")));
    }
}

#[test]
fn failed_predicate_used_as_data_and_in_an_objection_is_not_a_positive_guard() {
    let result = advise(SOURCE, &[&["rejected"]]);
    let findings = bypasses(&result);
    assert_eq!(findings.len(), 1, "{result}");
    assert_eq!(findings[0]["rule"], "required_condition_bypassed");
    assert_eq!(
        findings[0]["observed"]["alternatives"][0]["requirements"],
        "not_met"
    );
}

#[test]
fn an_observed_derivation_never_cites_a_defeated_alternative_as_accepted() {
    // Defeat the first, otherwise usable route to calibrated. A purely
    // structural traversal would pick by_hand as its witness.
    let source = SOURCE.replace(
        "challenge = [evidence rejected]",
        "challenge = [evidence inspected]",
    );
    let result = advise(&source, &[&["rejected"], &["automatic"]]);
    let findings = bypasses(&result);
    assert_eq!(findings.len(), 2, "{result}");
    assert_eq!(findings[0]["rule"], "required_condition_bypassed");
    let accepted = findings[0]["observed"]["witness_arguments"]
        .as_array()
        .unwrap();
    assert!(accepted.contains(&json!("by_machine")) && !accepted.contains(&json!("by_hand")));
    assert_eq!(findings[1]["rule"], "possible_condition_bypass");
    assert!(
        findings[1]["observed"]["witness_arguments"]
            .as_array()
            .unwrap()
            .contains(&json!("by_hand"))
    );
}

#[test]
fn partial_search_never_reports_complete_analysis() {
    let limits = ExecutionLimits {
        composed_edges: 32,
        ..ExecutionLimits::default()
    };
    let result = advise_with_limits(
        SOURCE,
        &[&["automatic"], &["manual"], &["inspected"], &["rejected"]],
        limits,
    );
    assert_eq!(result["assessment_complete"], true);
    assert_eq!(result["analysis_complete"], false);
    assert_eq!(result["suggestions_complete"], false);
    assert!(!result["analysis_limits"].as_array().unwrap().is_empty());
}

#[test]
fn a_long_derivation_discloses_omitted_witness_arguments() {
    let mut source = SOURCE.trim_end().strip_suffix('}').unwrap().to_owned();
    let mut previous = "calibrated".to_owned();
    for i in 0..18 {
        let next = format!("stage_{i}");
        source.push_str(&format!("claim {next} {{\n statement \"Calibration still applies.\"\n}}\nargument relay_{i} = [premises {previous}] via report => {next}\n"));
        previous = next;
    }
    source.push_str("}\n");
    source = source.replace(
        "premises calibrated, examined",
        &format!("premises {previous}, examined"),
    );
    let result = advise(&source, &[&["rejected"]]);
    let findings = bypasses(&result);
    let observed = &findings[0]["observed"];
    assert_eq!(observed["witness_arguments"].as_array().unwrap().len(), 16);
    // The complete derivation contains combine, inspect, 18 relays and one calibration argument.
    assert_eq!(observed["witness_omitted"], 5);
}
