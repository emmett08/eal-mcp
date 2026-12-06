//! A failed rival prediction, an unobserved rival and a live objection require
//! different advice, even when the same claim remains in scope.
use eal_core::{ExecutionLimits, methods::default_registry};
use eal_runtime::{
    process::Supervisor,
    scheduler::CollectionScheduler,
    service::{ReasoningService, ServiceConfig},
};
use serde_json::{Value, json};
use std::time::Duration;

const SOURCE: &str = r#"language "EAL/4"
environment bench {
 require true
}
context environment bench, kind calculation, max_age 86400 {
 evidence check {
   input {}
   derive object("ok",true)
   require ok == true
 }
 evidence record {
   input {}
   derive object("reading",false)
   require reading == true
 }
 evidence unrelated {
   input {}
   derive object("ok",true)
   require ok == true
 }
 assumption applicable {
   statement "This standard applies."
   validate check
 }
 reasoning infer {
   method "structured/1"
   rationale "The bench checks apply to this batch."
 }
 claim allowed {
   statement "The batch meets the standard."
 }
 claim exception {
   statement "A contrary reading exists."
 }
 argument pass = [assumptions applicable] via infer => allowed
 argument exception_test = [evidence record] via infer => exception
 objection challenge = [premises exception] -x> claim allowed
}
"#;

fn advise(source: &str, required: &[&str]) -> Value {
    let dir = std::env::temp_dir().join(format!("eal-diagnostics-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    let service = ReasoningService::new(ServiceConfig {
        workspace: dir.clone(),
        registry_path: None,
        database_path: None,
        method_registry: default_registry().clone(),
        method_executor: None,
        scheduler: CollectionScheduler::default(),
        supervisor: Supervisor::new(dir.join("unused")),
        limits: ExecutionLimits::default(),
        lease_timeout: Duration::from_secs(1),
    })
    .unwrap();
    let execution = service.execute(source, &json!({}), None, None).unwrap();
    let result = service
        .suggest_revisions(
            source,
            "allowed",
            execution["assessment"]["assessment_id"].as_str().unwrap(),
            &required.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            &[],
            100,
        )
        .unwrap();
    drop(service);
    std::fs::remove_dir_all(dir).unwrap();
    result
}

fn item<'a>(result: &'a Value, rule: &str, id: &str) -> &'a Value {
    result["suggestions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["rule"] == rule && s["target"]["id"] == id)
        .unwrap_or_else(|| panic!("Missing {rule} on {id}: {result}"))
}

#[test]
fn a_measured_rival_negative_is_quiet_but_an_undefined_test_leaves_a_gap() {
    let settled = advise(SOURCE, &[]);
    assert_eq!(settled["claim_status"], "supported");
    assert_eq!(settled["suggestions"], json!([]));
    let gap = advise(
        &SOURCE.replace("require reading == true", "require absent == true"),
        &[],
    );
    assert_eq!(gap["claim_status"], "supported");
    assert_eq!(
        item(&gap, "resolve_evidence", "record")["observed"]["issues"],
        json!(["predicate_unresolved"])
    );
    assert_eq!(
        item(&gap, "inactive_objection_gap", "challenge")["observed"]["example_gap"],
        "record"
    );
    let observed = &item(&gap, "resolve_evidence", "record")["observed"];
    assert_eq!(
        observed["predicate_failures"],
        json!([{"path":"absent","issue":"missing_field"}])
    );
    assert_eq!(observed["predicate_failures_omitted"], 0);
    assert_eq!(observed["check_fields"], json!(["absent"]));
    assert_eq!(observed["check_fields_omitted"], 0);
    let rival = advise(&SOURCE.replace("reading == true", "reading == false"), &[]);
    assert_eq!(rival["claim_status"], "contested");
    assert_eq!(
        item(&rival, "live_objection", "challenge")["observed"]["status"],
        "active"
    );
}

#[test]
fn distinguish_inventory_errors_and_do_not_attribute_a_location_to_a_missing_declaration() {
    let result = advise(SOURCE, &["allowed", "unrelated", "check"]);
    assert_eq!(
        item(&result, "undeclared_evidence", "allowed")["target"]["location"],
        Value::Null
    );
    item(&result, "disconnected_evidence", "unrelated");
    item(&result, "missing_provenance", "check");
}

#[test]
fn preserve_a_failed_validation_and_identify_expired_assumptions() {
    let negative = advise(&SOURCE.replace("validate check", "validate record"), &[]);
    assert_eq!(negative["claim_status"], "unsupported");
    item(&negative, "retain_negative_evidence", "record");
    let expired = advise(
        &SOURCE.replace(
            "validate check",
            "validate check\n   valid_until \"2000-01-01T00:00:00Z\"",
        ),
        &[],
    );
    assert_eq!(
        item(&expired, "assumption_scope", "applicable")["observed"]["time_status"],
        "expired"
    );
}
