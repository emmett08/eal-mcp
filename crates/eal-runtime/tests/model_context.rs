use eal_runtime::model_context::ModelContextBuilder;
use serde_json::{Value, json};

fn registered() -> Value {
    json!({"assessed_at":"2026-09-28T10:00:00Z","assessment_id":"assessment-123","claim":"pressure","status":"contested","packet":{
        "assessment_id":"assessment-123","claims":{"pressure":{"status":"contested","statement":"The measured pressure meets the declared threshold.","statement_truncated":false,"prose_verified":false,"typed_result":{"path":"pressure","operator":"==","expected":1,"unit":null}}},
        "arguments":{"experiment":{"status":"contested","conclusion":"pressure","premises":[],"method_result":{"status":"supported","method":"structured/1","binding":{"status":"bound","evidence_id":"trial","actual":1}}}},
        "assumptions":{"calibration":{"status":"supported","validation":"trial"}},"evidence":{"trial":{"status":"unavailable","availability_issues":["predicate_not_met"]}},"summary_complete":true,"omitted":{}}})
}
#[test]
fn native_context_preserves_selected_claim_status_and_qualification() {
    let assessment = registered();
    let original = assessment.clone();
    let context = ModelContextBuilder::new().build(&assessment).unwrap();
    assert_eq!(context["claim_id"], "pressure");
    assert_eq!(context["claim_status"], "contested");
    assert_eq!(context["claims"]["pressure"]["prose_verified"], false);
    assert_eq!(context["evidence"]["trial"]["requirements"], "not_met");
    assert_eq!(assessment, original);
}

#[test]
fn forged_raw_fields_and_mismatched_metadata_are_rejected() {
    let mut registered = registered();
    registered["packet"]["evidence"]["trial"]["value"] = json!("raw-secret");
    assert!(ModelContextBuilder::new().build(&registered).is_err());
    registered["packet"]["evidence"]["trial"]
        .as_object_mut()
        .unwrap()
        .remove("value");
    registered["status"] = json!("supported");
    assert!(
        ModelContextBuilder::new()
            .build(&registered)
            .unwrap_err()
            .contains("status differs")
    );
}

#[test]
fn nested_projection_fields_cannot_carry_raw_payloads_or_false_qualification() {
    let registered = registered();
    for pointer in [
        "/packet/arguments/experiment/method_result/binding/actual",
        "/packet/claims/pressure/typed_result/expected",
        "/packet/assumptions/calibration/validation",
        "/packet/evidence/trial/availability_issues",
        "/packet/omitted",
    ] {
        let mut forged = registered.clone();
        *forged.pointer_mut(pointer).unwrap() = json!({"raw": "PRIVATE_PAYLOAD"});
        assert!(
            ModelContextBuilder::new().build(&forged).is_err(),
            "{pointer}"
        );
    }
    let mut forged = registered;
    forged["packet"]["claims"]["pressure"]["statement_truncated"] = json!(true);
    forged["packet"]["claims"]["pressure"]["prose_verified"] = json!(true);
    assert!(
        ModelContextBuilder::new()
            .build(&forged)
            .unwrap_err()
            .contains("complete statement")
    );
}

#[test]
fn negative_predicate_is_distinct_from_missing_or_stale_measurement() {
    let registered = json!({"assessment_id":"stored", "assessed_at":"2026-09-28T10:00:00Z", "claim":"c", "status":"unsupported", "packet": {
        "claims": {"c": {"status": "unsupported"}}, "evidence": {
            "pass": {"status":"available", "availability_issues":[]},
            "negative": {"status":"unavailable", "availability_issues":["predicate_not_met"]},
            "stale_negative": {"status":"unavailable", "availability_issues":["predicate_not_met","stale_observation"]},
            "missing": {"status":"unavailable", "availability_issues":["missing_observation"]}}, "summary_complete": false, "omitted": {"details":"packet_byte_limit"}}});
    let context = ModelContextBuilder::new().build(&registered).unwrap();
    assert_eq!(context["evidence"]["pass"]["requirements"], "met");
    assert_eq!(context["evidence"]["negative"]["requirements"], "not_met");
    assert_eq!(
        context["evidence"]["stale_negative"]["requirements"],
        "unresolved"
    );
    assert_eq!(context["evidence"]["missing"]["requirements"], "unresolved");
}

#[test]
fn packet_wide_issue_omissions_preserve_uncertainty_for_all_unavailable_evidence() {
    for (omitted, expected) in [
        (json!({}), "not_met"),
        (json!({"availability_issues":0}), "not_met"),
        (json!({"availability_issues":1}), "unresolved"),
    ] {
        let mut assessment = registered();
        assessment["packet"]["summary_complete"] = json!(false);
        assessment["packet"]["omitted"] = omitted.clone();
        assessment["packet"]["evidence"]["other_negative"] =
            json!({"status":"unavailable","availability_issues":["predicate_not_met"]});
        assessment["packet"]["evidence"]["pass"] =
            json!({"status":"available","availability_issues":[]});
        let context = ModelContextBuilder::new().build(&assessment).unwrap();
        for id in ["trial", "other_negative"] {
            assert_eq!(
                context["evidence"][id]["requirements"], expected,
                "{id}: {omitted}"
            );
        }
        assert_eq!(context["evidence"]["pass"]["requirements"], "met");
    }
}

#[test]
fn legacy_packet_conversion_retains_ambiguity_and_does_not_certify_projection_coverage() {
    for (schema, complete) in [
        ("EAL/assessment-packet/2", true),
        ("EAL/assessment-packet/3", false),
    ] {
        let mut input = registered();
        let packet = &mut input["packet"];
        packet["schema"] = json!(schema);
        if !complete {
            packet["complete"] = json!(false);
            packet["claims"]["pressure"]["assessment_complete"] = json!(false);
        }
        let method = &mut packet["arguments"]["experiment"]["method_result"];
        method["require_holds"] = json!([true, false]);
        method["require_omitted"] = json!(1);
        let result = ModelContextBuilder::new().build(&input).unwrap();
        assert_eq!(result["complete"], complete);
        assert_eq!(result["summary_complete"], false);
        assert_eq!(result["omitted"]["legacy_projection"], 1);
        assert_eq!(result["omitted"]["method_requirements"], 1);
        let method = &result["arguments"]["experiment"]["method_result"];
        assert_eq!(method["require_results"], json!(["met", "unresolved"]));
        assert!(method.get("require_holds").is_none());
    }
}
