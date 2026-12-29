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
    reports_with_third(directives, semantics, query_mode, None)
}

fn reports_with_third(
    directives: &str,
    semantics: &str,
    query_mode: &str,
    third: Option<bool>,
) -> Value {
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
    let mut records = json!({
        "first":native_case::observation(&source,"first",&context,json!({"early":true})),
        "second":native_case::observation(&source,"second",&context,json!({"early":false}))
    });
    if let Some(early) = third {
        records["third"] =
            native_case::observation(&source, "third", &context, json!({"early":early}));
    }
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

#[test]
fn export_checks_the_selected_query_independently_of_the_authored_claim() {
    let limits = ExecutionLimits::default();
    let export = |input: &Value| eal_aspic::export_aspic_view(input, &limits);
    let mut unconstructed = native_case::case();
    unconstructed["records"] = json!({});
    let mut outside = unconstructed.clone();
    outside["context"] = json!({"site":"elsewhere"});
    // A disconnected odd cycle leaves the complete theory without a stable extension.
    let cycle = r#"
 claim a {
  statement "First alternative."
 }
 claim b {
  statement "Second alternative."
 }
 claim c {
  statement "Third alternative."
 }
 argument from_a = [evidence first] via report => a
 argument from_b = [evidence first] via report => b
 argument from_c = [evidence first] via report => c
 contrary a to b reviewed "Fixture conflicts"
 contrary b to c reviewed "Fixture conflicts"
 contrary c to a reviewed "Fixture conflicts"
 "#;
    for (result, query, expected) in [
        (
            reports(cycle, "stable", "sceptical"),
            "no_extension",
            "unsupported",
        ),
        (
            reports("", "preferred", "credulous"),
            "accepted",
            "supported",
        ),
        (
            reports("", "preferred", "sceptical"),
            "undecided",
            "contested",
        ),
        (
            reports(
                r#"prefer right over left reviewed "Review of the rules""#,
                "grounded",
                "sceptical",
            ),
            "rejected",
            "contested",
        ),
        (compile(&unconstructed), "unconstructed", "unsupported"),
        (compile(&outside), "unconstructed", "out_of_scope"),
    ] {
        assert_eq!(result["formal"]["query_status"], query);
        assert_eq!(result["claim_status"], expected);
        assert_eq!(
            result["source_map"]["goal"]["in_scope"],
            expected != "out_of_scope"
        );
        let view = export(&result).unwrap();
        assert_eq!(view["claim_status"], expected);
        assert_eq!(
            view["authored_claim_status"],
            result["authored_claim_status"]
        );

        for changed in ["supported", "unsupported", "contested", "out_of_scope"] {
            if changed != expected {
                let mut stale = result.clone();
                stale["claim_status"] = json!(changed);
                assert!(export(&stale).unwrap_err().contains("claim_status"));
            }
        }
        let mut from_scope = result.clone();
        from_scope
            .as_object_mut()
            .unwrap()
            .remove("authored_claim_status");
        from_scope.as_object_mut().unwrap().remove("claim_status");
        assert_eq!(export(&from_scope).unwrap()["claim_status"], expected);
        let mut wrong_scope = result.clone();
        wrong_scope["source_map"]["goal"]["in_scope"] = json!(expected == "out_of_scope");
        assert!(export(&wrong_scope).unwrap_err().contains("scope"));
        wrong_scope["source_map"]["goal"]["in_scope"] = json!("yes");
        assert!(export(&wrong_scope).is_err());

        // Agreement among supplied fields cannot override a goal-producing rule.
        if query != "unconstructed" {
            let mut forged = result.clone();
            forged["source_map"]["goal"]["in_scope"] = json!(false);
            forged["claim_status"] = json!("out_of_scope");
            forged["authored_claim_status"] = json!("out_of_scope");
            assert!(export(&forged).unwrap_err().contains("scope"));
            forged["source_map"]["goal"]
                .as_object_mut()
                .unwrap()
                .remove("in_scope");
            assert!(export(&forged).unwrap_err().contains("scope"));
        }

        // Earlier compilations supplied scope through the authored status only.
        let mut legacy = result.clone();
        legacy["source_map"]["goal"]
            .as_object_mut()
            .unwrap()
            .remove("in_scope");
        assert_eq!(export(&legacy).unwrap()["claim_status"], expected);
        legacy["claim_status"] = if expected == "supported" {
            json!("contested")
        } else {
            json!("supported")
        };
        assert!(export(&legacy).unwrap_err().contains("claim_status"));
        legacy
            .as_object_mut()
            .unwrap()
            .remove("authored_claim_status");
        assert!(export(&legacy).unwrap()["claim_status"].is_null());
        let bare =
            json!({"theory":result["theory"],"formal":result["formal"],"claim_status":"supported"});
        assert!(export(&bare).unwrap()["claim_status"].is_null());
    }
}

#[test]
fn transitive_priorities_depend_on_emitted_intermediates() {
    let steps = r#"
 evidence third {
  tool reader
  input {"instrument":3}
  require early == true
 }
 claim other {
  statement "The third instrument reported an early finish."
 }
 argument middle = [evidence third] via report => other
 prefer left over middle reviewed "Review of the first pair"
 prefer middle over right reviewed "Review of the second pair"
 prefer first over third reviewed "Review of the instruments"
 "#;
    let direct = format!("{steps}\n prefer left over right reviewed \"Independent comparison\"");
    for (available, directives, count, status) in [
        (true, steps, 3, "accepted"),
        (false, steps, 0, "undecided"),
        (false, direct.as_str(), 1, "accepted"),
    ] {
        let result = reports_with_third(directives, "grounded", "sceptical", Some(available));
        assert_eq!(result["formal"]["query_status"], status);
        assert_eq!(result["formal"]["preference"], "last_link_partial");
        assert_eq!(
            result["theory"]["priorities"].as_array().unwrap().len(),
            count
        );
        assert_eq!(result["routes"]["middle"]["emitted"], available);
        let missing = if available {
            json!([])
        } else {
            json!([
                {"kind":"rule","higher":"left","lower":"middle","missing":["middle"]},
                {"kind":"rule","higher":"middle","lower":"right","missing":["middle"]},
                {"kind":"premise","higher":"first","lower":"third","missing":["third"]}
            ])
        };
        assert_eq!(result["source_map"]["inactive_priorities"], missing);
        eal_aspic::export_aspic_view(&result, &ExecutionLimits::default()).unwrap();
    }
}

#[test]
fn an_emitted_rule_can_carry_a_priority_even_without_a_complete_derivation() {
    let directives = r#"
 claim missing {
  statement "A separate observation reached the reviewer."
 }
 claim other {
  statement "The reviewer can use the separate observation."
 }
 argument middle = [premises missing] via report => other
 prefer left over middle reviewed "Review of the first pair"
 prefer middle over right reviewed "Review of the second pair"
 "#;
    let result = reports(directives, "grounded", "sceptical");
    assert_eq!(result["routes"]["middle"]["emitted"], true);
    assert_eq!(result["routes"]["middle"]["argument_ids"], json!([]));
    assert_eq!(result["source_map"]["inactive_priorities"], json!([]));
    assert_eq!(result["formal"]["query_status"], "accepted");
}

#[test]
fn definitions_preserve_the_theory_with_and_without_evidence() {
    let mut original = native_case::case();
    let mut annotated = original.clone();
    let source = native_case::SOURCE.replace(
        "claim working {",
        "definition Pass {\n statement \"The measured result is true.\"\n}\nclaim working {\n definitions [Pass]",
    );
    annotated["source"] = json!(source);
    annotated["records"]["observed"] = native_case::observation(
        &source,
        "observed",
        &annotated["context"],
        json!({"passed":true}),
    );
    for expected in ["supported", "unsupported"] {
        let before = compile(&original);
        let after = compile(&annotated);
        assert!(before["source_map"].get("definitions").is_none());
        assert_eq!(
            after["source_map"]["definitions"]["Pass"]["statement"],
            "The measured result is true."
        );
        assert_eq!(
            after["source_map"]["definition_references"]["working"],
            json!(["Pass"])
        );
        assert_eq!(after["theory"], before["theory"]);
        assert_eq!(after["claim_status"], expected);
        assert_eq!(after["authored_claim_status"], expected);
        original["records"] = json!({});
        annotated["records"] = json!({});
    }
}

// The setting recorded at startup and the switch reading concern the same run.
// Refresh the observation identities for each revision of the source.
fn switch_position(mode: &str, challenge: &str) -> Value {
    let source = format!(
        r#"language "EAL/4"
environment lab {{
 require true
}}
tool reader {{
 version "1"
}}
context environment lab, kind test, max_age 60 {{
 evidence G1 {{
  tool reader
  input {{"source":"startup"}}
  require on == true
 }}
 evidence G2 {{
  tool reader
  input {{"source":"switch"}}
  require on == false
 }}
 assumption A1 {{
  statement "The switch stayed on throughout the run."
  validate G1
 }}
 reasoning W1{mode} {{
  method "structured/1"
  rationale "A setting that persists throughout the run holds at the end."
 }}
 claim C1 {{
  statement "The switch was on at the end."
 }}
 argument ARG1 = [assumptions A1] via W1 => C1
 {challenge}
}}
"#
    );
    let context = json!({});
    let records = json!({
        "G1": native_case::observation(&source, "G1", &context, json!({"on":true})),
        "G2": native_case::observation(&source, "G2", &context, json!({"on":false}))
    });
    compile_eal_aspic(
        &source,
        &records,
        CompileOptions::new("C1", native_case::NOW, &context),
    )
    .unwrap()
    .to_dict()
    .unwrap()
}

#[test]
fn authored_roles_and_modes_preserve_defeasible_rules_and_attack_witnesses() {
    // Deliberately mismatched prefixes exercise the independence of identifiers.
    for (id, role, target) in [
        ("R1", "underminer", "assumption A1"),
        ("UC1", "undercutter", "reasoning W1"),
        ("challenge", "undercutter", "argument ARG1"),
        ("UM1", "rebuttal", "claim C1"),
    ] {
        let generic = switch_position("", &format!("objection {id} = [evidence G2] -x> {target}"));
        let annotated = switch_position(
            " : deductive",
            &format!("objection {id} : {role} = [evidence G2] -x> {target}"),
        );
        let old = &generic["source_map"];
        assert!(old["arguments"]["ARG1"].get("reasoning_mode").is_none());
        assert!(old["objections"][id].get("role").is_none());
        let map = &annotated["source_map"];
        assert_eq!(map["objections"][id]["role"], role);
        let route = &map["arguments"]["ARG1"];
        assert_eq!(route["reasoning_mode"], "deductive");
        assert_eq!(route["computation"]["method"], "structured/1");
        assert_eq!(route["rule_kind"], "defeasible");
        for key in ["theory", "formal", "routes", "authored_claim_status"] {
            assert_eq!(annotated[key], generic[key], "{role}: {key}");
        }
        assert_eq!(annotated["authored_claim_status"], "contested");
        assert_eq!(annotated["formal"]["query_status"], "rejected");
        let defeats = annotated["formal"]["defeats"].as_array().unwrap();
        assert!(!defeats.is_empty());
        assert!(defeats.iter().all(|w| w["kind"] == "undercut"));
    }
}

#[test]
fn reviewed_contrary_generates_a_rebut_without_an_authored_objection() {
    let result = switch_position(
        " : deductive",
        r#"claim C2 {
  statement "The switch was off at the end."
 }
 reasoning W2 {
  method "structured/1"
  rationale "The final reading reports the switch position."
 }
 argument ARG2 = [evidence G2] via W2 => C2
 contrary C2 to C1 reviewed "One binary switch at the same instant.""#,
    );
    assert_eq!(result["authored_claim_status"], "supported");
    assert_eq!(result["formal"]["query_status"], "rejected");
    let defeats = result["formal"]["defeats"].as_array().unwrap();
    assert_eq!(defeats.len(), 1);
    assert_eq!(defeats[0]["kind"], "rebut");
}

#[test]
fn qualifier_evidence_controls_emission_and_remains_an_antecedent() {
    let source = format!(
        "{}{}",
        native_case::SOURCE,
        r#"
evidence certificate {
 tool reader
 kind test
 environment lab
 max_age 60
 input {"sample":2}
 require valid
}
qualifier Q1 : applicability {
 statement "The certificate is current."
 target argument support
 evidence [certificate]
}
"#
    );
    let mut case = native_case::case();
    case["source"] = json!(source);
    case["records"]["observed"] = native_case::observation(
        &source,
        "observed",
        &case["context"],
        json!({"passed":true}),
    );
    for valid in [false, true, false, true] {
        case["records"]["certificate"] = native_case::observation(
            &source,
            "certificate",
            &case["context"],
            json!({"valid":valid}),
        );
        let result = compile(&case);
        let map = &result["source_map"];
        let route = &map["arguments"]["support"];
        assert_eq!(route["qualifiers"], json!(["Q1"]));
        assert_eq!(map["qualifiers"]["Q1"]["target"], "support");
        assert!(map["qualifiers"]["Q1"]["span"]["line"].is_number());
        assert_eq!(route["emitted"], valid);
        assert_eq!(route["antecedents"].as_array().unwrap().len(), 2);
        assert_eq!(result["formal"]["query_accepted"], valid);
        assert_eq!(result["authored_claim_status"] == "supported", valid);
    }
}
