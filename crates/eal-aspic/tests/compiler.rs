//! Native snapshot identities and scope remain independently checkable.
#[path = "../../../tests/native_case.rs"]
mod native_case;
use eal_aspic::{CompileOptions, compile_eal_aspic};
use eal_core::{ExecutionLimits, canonical, methods};
use serde_json::{Value, json};
fn compile(case: &Value) -> Value {
    compile_eal_aspic(
        case["source"].as_str().unwrap(),
        &case["records"],
        CompileOptions::new(
            case["goal"].as_str().unwrap(),
            case["now"].as_str().unwrap(),
            &case["context"],
        ),
    )
    .unwrap()
    .to_dict()
    .unwrap()
}
#[test]
fn source_snapshot_retains_exact_observation_identity_and_authored_results() {
    let case = native_case::case();
    let result = compile(&case);
    assert_eq!(result["claim_status"], "supported");
    assert_eq!(result["authored_claim_status"], "supported");
    assert_eq!(result["formal"]["query_accepted"], true);
    let mapping = &result["source_map"];
    let limits = ExecutionLimits::default();
    assert_eq!(
        mapping["theory_digest"],
        canonical::canonical_digest(&result["theory"], &limits).unwrap()
    );
    assert_eq!(
        mapping["method_registry_fingerprint"],
        methods::default_registry().fingerprint()
    );
    assert_eq!(
        mapping["evidence"]["observed"]["identity"]["collected_at"],
        native_case::NOW
    );
    assert_eq!(
        mapping["backend"]["module_digest"],
        eal_aspic::registry::module_identity()
    );
    assert_eq!(compile(&case), result);
}
#[test]
fn stale_missing_and_measured_negative_records_remain_distinct() {
    let mut case = native_case::case();
    case["now"] = json!("2026-10-24T12:01:00.000001Z");
    let stale = compile(&case);
    assert_eq!(stale["claim_status"], "unsupported");
    assert_eq!(
        stale["source_map"]["evidence"]["observed"]["availability_issues"],
        json!(["stale_observation"])
    );
    case["now"] = json!(native_case::NOW);
    case["records"] = json!({});
    let missing = compile(&case);
    assert_eq!(
        missing["source_map"]["evidence"]["observed"]["availability_issues"],
        json!(["missing_observation"])
    );
    case["records"] = json!({"observed":native_case::observation(native_case::SOURCE,"observed",&case["context"],json!({"passed":false}))});
    let negative = compile(&case);
    assert_eq!(negative["claim_status"], "unsupported");
    assert_eq!(
        negative["source_map"]["evidence"]["observed"]["availability_issues"],
        json!(["predicate_not_met"])
    );
}
#[test]
fn compiler_options_preserve_all_selected_semantics_and_query_modes() {
    let case = native_case::case();
    for semantics in ["grounded", "preferred", "stable"] {
        for query in ["credulous", "sceptical"] {
            for preference in ["minimum_rank", "last_link_rank", "last_link_partial"] {
                let mut options =
                    CompileOptions::new("working", native_case::NOW, &case["context"]);
                options.semantics = semantics;
                options.query_mode = query;
                options.preference = Some(preference);
                let result = compile_eal_aspic(native_case::SOURCE, &case["records"], options)
                    .unwrap()
                    .solve()
                    .unwrap();
                assert_eq!(result["formal"]["semantics"], semantics);
                assert_eq!(result["formal"]["query_mode"], query);
                assert_eq!(result["formal"]["query_accepted"], true);
            }
        }
    }
}

#[test]
fn explicit_formal_method_is_assessed_without_recursive_source_compilation() {
    let case = native_case::typed_case();
    let registry = eal_aspic::aspic_registry();
    let mut options = CompileOptions::new("accepted", native_case::NOW, &case["context"]);
    options.registry = Some(&registry);
    let error =
        compile_eal_aspic(case["source"].as_str().unwrap(), &case["records"], options).unwrap_err();
    assert!(
        matches!(error, eal_aspic::AspicError::Invalid(_)),
        "{error}"
    );
    assert!(
        error.to_string().contains("argumentation/aspic/2"),
        "{error}"
    );
}

fn reports(directives: &str, semantics: &str, query_mode: &str) -> Value {
    let source = format!(
        r#"language "EAL/4"
environment lab {{
 require true
}}
tool reader {{
 version "1"
}}
context environment lab, kind test, max_age 60 {{
 evidence first {{
  tool reader
  input {{"instrument":1}}
  require early == true
 }}
 evidence second {{
  tool reader
  input {{"instrument":2}}
  require early == false
 }}
 reasoning report {{
  method "structured/1"
  rationale "Each instrument reports the same finish against the same deadline."
 }}
 claim early {{
  statement "The finish preceded the deadline."
 }}
 claim late {{
  statement "The finish followed the deadline."
 }}
 argument left = [evidence first] via report => early
 argument right = [evidence second] via report => late
 contrary early to late reviewed "One finish and one deadline"
 contrary late to early reviewed "One finish and one deadline"
 {directives}
}}
"#
    );
    let context = json!({});
    let records = json!({
        "first":native_case::observation(&source,"first",&context,json!({"early":true})),
        "second":native_case::observation(&source,"second",&context,json!({"early":false}))
    });
    let mut options = CompileOptions::new("early", native_case::NOW, &context);
    options.semantics = semantics;
    options.query_mode = query_mode;
    compile_eal_aspic(&source, &records, options)
        .unwrap()
        .to_dict()
        .unwrap()
}

#[test]
fn grounded_route_labels_remain_distinct_from_membership_in_preferred_extensions() {
    for (mode, status) in [("credulous", "accepted"), ("sceptical", "undecided")] {
        let result = reports("", "preferred", mode);
        let formal = &result["formal"];
        assert_eq!(formal["query_status"], status);
        assert_eq!(formal["grounded_status"], "undecided");
        let extensions = formal["extensions"].as_array().unwrap();
        assert_eq!(extensions.len(), 2);
        for name in ["left", "right"] {
            let route = &result["routes"][name];
            assert_eq!(route["label_semantics"], "grounded");
            assert_eq!(route["status"], "undecided");
            assert_eq!(route["labels"], json!(["undecided"]));
            let ids = route["argument_ids"].as_array().unwrap();
            assert_eq!(ids.len(), 1);
            assert_eq!(
                extensions
                    .iter()
                    .filter(|e| e.as_array().unwrap().contains(&ids[0]))
                    .count(),
                1
            );
        }
        let view = eal_aspic::export_aspic_view(&result, &ExecutionLimits::default()).unwrap();
        assert_eq!(view["formal_status"], "undecided");
        assert_eq!(view["query_status"], status);
    }
}

#[test]
fn comparing_the_report_rules_can_leave_a_source_preference_unused() {
    let rank = r#"rank second 450 reviewed "Instrument review""#;
    let premise = r#"prefer first over second reviewed "Instrument review""#;
    let rule = r#"prefer left over right reviewed "Review of both inferences""#;
    let both = format!("{rank}\n {premise}");
    for (directives, policy, status) in [
        (rank, "minimum_rank", "accepted"),
        (premise, "last_link_partial", "undecided"),
        (&both, "last_link_partial", "undecided"),
        (rule, "last_link_partial", "accepted"),
    ] {
        let result = reports(directives, "grounded", "sceptical");
        assert_eq!(result["authored_claim_status"], "supported");
        assert_eq!(result["formal"]["query_status"], status);
        let basis = &result["preference_basis"];
        assert_eq!(basis["policy"], policy);
        assert_eq!(basis["uses_numeric_ranks"], policy == "minimum_rank");
        if policy == "minimum_rank" {
            assert_eq!(basis["last_links"], json!({}));
            continue;
        }
        for name in ["left", "right"] {
            let route = &result["routes"][name];
            let id = route["argument_ids"][0].as_str().unwrap();
            assert_eq!(
                basis["last_links"][id],
                json!({
                    "last_rule_ids":[route["rule_id"]],"ordinary_atoms":[]
                })
            );
        }
    }
}

#[test]
fn strict_steps_inherit_the_last_defeasible_rules_or_the_ordinary_premises() {
    let context = json!({"site":"bench"});
    for strict_support in [false, true] {
        let mut source = format!(
            "{}strict propagate reviewed \"Implication checked\"\n",
            native_case::SOURCE
        );
        if strict_support {
            source.push_str("strict support reviewed \"Test definition checked\"\n");
        }
        let observed =
            native_case::observation(&source, "observed", &context, json!({"passed":true}));
        let mut options = CompileOptions::new("downstream", native_case::NOW, &context);
        options.preference = Some("last_link_rank");
        let result = compile_eal_aspic(&source, &json!({"observed":observed}), options)
            .unwrap()
            .to_dict()
            .unwrap();
        let id = result["routes"]["propagate"]["argument_ids"][0]
            .as_str()
            .unwrap();
        let expected = if strict_support {
            json!({"last_rule_ids":[], "ordinary_atoms":[result["source_map"]["evidence"]["observed"]["atom"]]})
        } else {
            json!({"last_rule_ids":[result["routes"]["support"]["rule_id"]], "ordinary_atoms":[]})
        };
        assert_eq!(result["preference_basis"]["last_links"][id], expected);
    }
}

#[test]
fn objection_undercuts_the_validation_rule_only_when_that_rule_is_constructed() {
    let source = r#"language "EAL/4"
environment lab {
 require true
}
tool reader {
 version "1"
}
context environment lab, kind test, max_age 60 {
 evidence setting {
  tool reader
  input {"source":"configuration"}
  require normal == true
 }
 evidence override {
  tool reader
  input {"source":"run"}
  require changed == true
 }
 assumption usual {
  statement "The configured mode applied to the run."
  validate setting
 }
 reasoning infer {
  method "structured/1"
  rationale "In the configured mode the row reports the finish."
 }
 claim finish {
  statement "The row reports the finish."
 }
 argument use = [assumptions usual] via infer => finish
 objection changed = [evidence override] -x> assumption usual
 rank override 1 reviewed "Low priority"
}
"#;
    let context = json!({});
    for normal in [false, true] {
        let records = json!({
            "setting":native_case::observation(source,"setting",&context,json!({"normal":normal})),
            "override":native_case::observation(source,"override",&context,json!({"changed":true}))
        });
        let options = CompileOptions::new("finish", native_case::NOW, &context);
        let result = compile_eal_aspic(source, &records, options)
            .unwrap()
            .to_dict()
            .unwrap();
        let validation = &result["source_map"]["assumptions"]["usual"];
        assert_eq!(validation["emitted"], normal);
        let formal = &result["formal"];
        if !normal {
            assert_eq!(formal["query_status"], "unconstructed");
            assert_eq!(formal["defeats"], json!([]));
            continue;
        }
        assert_eq!(formal["query_status"], "rejected");
        let step = formal["arguments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["rule_id"] == validation["rule_id"])
            .unwrap();
        let witnesses = formal["defeats"].as_array().unwrap();
        assert_eq!(witnesses.len(), 2);
        assert!(
            witnesses
                .iter()
                .all(|w| w["kind"] == "undercut" && w["subargument"] == step["id"])
        );
        for target in [&step["id"], &result["routes"]["use"]["argument_ids"][0]] {
            assert!(witnesses.iter().any(|w| w["target"] == *target));
        }
    }
}
