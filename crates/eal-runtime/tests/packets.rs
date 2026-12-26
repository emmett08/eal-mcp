use eal_runtime::packets::{AssessmentPacketBuilder, PacketLimits};
use serde_json::{Value, json};

fn assessment() -> Value {
    json!({"valid":true,"complete":true,"assessment_id":"stored","claims":{"pressure":{"status":"contested","statement":"The measured pressure meets the declared threshold.","supporting_arguments":[],"contested_arguments":["experiment"]}},
        "arguments":{"experiment":{"status":"contested","conclusion":"pressure","reasoning_result":{"status":"supported","method":"structured/1","details":{"authored":true}},"dependencies":{"evidence":["trial"],"assumptions":[],"premises":[]}}},
        "evidence":{"trial":{"status":"available","availability_issues":[]}}})
}

#[test]
fn ignored_raw_payloads_cannot_evade_depth_or_finite_admission() {
    let mut assessment = json!({"valid": true, "assessment_id": "stored", "claims": {"c": {"status": "unsupported", "statement": "Bounded authored proposition."}}});
    let mut deep = Value::Null;
    for _ in 0..130 {
        deep = json!([deep]);
    }
    assessment["unprojected"] = deep;
    assert!(
        AssessmentPacketBuilder::default()
            .build(&assessment, None, None)
            .unwrap_err()
            .contains("resource limit")
    );
    assessment["unprojected"] = serde_json::from_str("1e9999").unwrap();
    assert!(
        AssessmentPacketBuilder::default()
            .build(&assessment, None, None)
            .unwrap_err()
            .contains("finite")
    );
}

#[test]
fn packet_limits_validate_even_when_constructed_without_deserialization() {
    assert!(
        AssessmentPacketBuilder::new(
            PacketLimits {
                max_outputs: 0,
                ..Default::default()
            },
            None
        )
        .is_err()
    );
    assert!(
        AssessmentPacketBuilder::new(
            PacketLimits {
                max_bytes: 4096,
                max_statement_bytes: 4096,
                ..Default::default()
            },
            None
        )
        .is_ok()
    );
}

#[test]
fn extension_outputs_require_installed_contract_and_dynamic_maps_stay_private() {
    let mut assessment = assessment();
    assessment["arguments"]["experiment"]["reasoning_result"]["method"] =
        json!("engineering/rms/1");
    assessment["arguments"]["experiment"]["reasoning_result"]["details"] =
        json!({"rms": 0, "private": "secret", "sample_count": 5});
    let claims = vec!["pressure".to_owned()];
    let no_registry = AssessmentPacketBuilder::default()
        .build(&assessment, Some(&claims), None)
        .unwrap();
    assert!(
        no_registry["arguments"]["experiment"]["method_result"]
            .get("outputs")
            .is_none()
    );
    let registry = eal_core::methods::engineering_registry();
    let with_registry = AssessmentPacketBuilder::new(PacketLimits::default(), Some(registry))
        .unwrap()
        .build(&assessment, Some(&claims), None)
        .unwrap();
    assert_eq!(
        with_registry["arguments"]["experiment"]["method_result"]["outputs"]["rms"],
        0
    );
    assert!(!with_registry.to_string().contains("secret"));
}

#[test]
fn byte_limited_handover_retains_scoped_statements_and_their_qualifications() {
    let mut assessment = assessment();
    let statements = [
        "The first pressure reading exceeded the specified range.",
        "The valve replacement took effect after that reading.",
        "Recheck the original gauge after it has stabilised.",
        "A reading from the bypass gauge cannot establish recovery.",
        "The historical claim applies only to the first reading.",
    ];
    let mut premises = Vec::new();
    for (i, statement) in statements.iter().enumerate() {
        let premise = format!("pressure_history.fact_{i}");
        let route = format!("pressure_history.measurement_route_{i}");
        let evidence = format!("pressure_history.gauge_observation_{i}");
        assessment["claims"][&premise] = json!({"status":"supported","statement":statement});
        assessment["arguments"][route] = json!({
            "status":"supported", "conclusion":premise,
            "reasoning_result":{"status":"supported","method":"structured/1",
                "details":{"authored":true,"mechanically_proved":false}},
            "dependencies":{"evidence":[evidence]}
        });
        assessment["evidence"][evidence] = json!({"status":"unavailable",
            "availability_issues":["predicate_not_met","stale_observation"],
            "run_id":format!("retained-reading-for-station-{i}"),"private":"PRIVATE_SAMPLE"});
        premises.push(premise);
    }
    assessment["arguments"]["experiment"]["dependencies"]["premises"] = json!(premises);
    assessment["claims"]["pressure"]["objections"] = json!(["gauge_drift"]);
    assessment["claims"]["pressure"]["undecided_objections"] = json!(["sample_timing"]);
    for (id, status) in [("gauge_drift", "active"), ("sample_timing", "undecided")] {
        assessment["objections"][id] =
            json!({"status":status,"target_kind":"claim","target":"pressure"});
    }

    let retrieve = |max_bytes| {
        AssessmentPacketBuilder::new(
            PacketLimits {
                max_bytes,
                max_availability_issues: 1,
                ..Default::default()
            },
            None,
        )
        .unwrap()
        .build(&assessment, Some(&["pressure".into()]), None)
        .unwrap()
    };

    let full = retrieve(16_384);
    assert!(serde_json::to_vec(&full).unwrap().len() > 4096);
    let compact = retrieve(4096);
    assert!(serde_json::to_vec(&compact).unwrap().len() <= 4096);
    assert_eq!(compact["assessment_id"], full["assessment_id"]);
    assert_eq!(compact["full_explanation"], full["full_explanation"]);
    assert_eq!(compact["summary_complete"], false);
    assert_eq!(compact["omitted"]["details"], "packet_byte_limit");
    assert_eq!(compact["omitted"]["availability_issues"], 5);
    assert_eq!(
        compact["claims"]["pressure"]["active_objections"],
        json!(["gauge_drift"])
    );
    assert_eq!(
        compact["claims"]["pressure"]["undecided_objections"],
        json!(["sample_timing"])
    );
    assert!(
        compact["claims"]["pressure"]
            .get("observation_ids")
            .is_none()
    );
    for key in [
        "objections",
        "assumptions",
        "premise_claims",
        "arguments",
        "evidence",
    ] {
        if compact.get(key).is_none() && !full[key].as_object().unwrap().is_empty() {
            assert_eq!(
                compact["omitted"][key],
                full[key].as_object().unwrap().len()
            );
        }
    }
    assert_eq!(compact["claims"]["pressure"]["status"], "contested");
    assert_eq!(
        compact["claims"]["pressure"]["statement"],
        assessment["claims"]["pressure"]["statement"]
    );
    assert_eq!(compact["claims"]["pressure"]["prose_verified"], false);
    assert_eq!(compact["premise_claims"], full["premise_claims"]);
    for (id, expected) in premises.iter().zip(statements) {
        assert_eq!(compact["premise_claims"][id]["statement"], expected);
        assert_eq!(compact["premise_claims"][id]["prose_verified"], false);
    }
    assert!(!compact.to_string().contains("PRIVATE_SAMPLE"));
    assert_eq!(retrieve(4096), compact);
}

#[test]
fn byte_limit_counts_wire_numbers_and_keeps_selected_status_when_meaning_will_not_fit() {
    let mut assessment = assessment();
    let long_number: Value = serde_json::from_str(&format!("1.{}", "0".repeat(4200))).unwrap();
    // Supply a representable comparison. Missing fields trigger a semantic
    // omission before the byte budget is applied.
    assessment["claims"]["pressure"]["proposition"] = json!({
        "unit":"Pa", "result":{"path":"pressure","operator":">=","expected":long_number}
    });
    let full = AssessmentPacketBuilder::new(PacketLimits::default(), None)
        .unwrap()
        .build(&assessment, None, None)
        .unwrap();
    assert_eq!(
        full["claims"]["pressure"]["typed_result"]["expected"],
        long_number
    );
    let limits = PacketLimits {
        max_bytes: 4096,
        ..Default::default()
    };
    let packet = AssessmentPacketBuilder::new(limits, None)
        .unwrap()
        .build(&assessment, None, None)
        .unwrap();
    assert!(serde_json::to_vec(&packet).unwrap().len() <= 4096);
    assert_eq!(packet["claims"]["pressure"]["status"], "contested");
    assert_eq!(packet["claims"]["pressure"]["prose_verified"], false);
    assert_eq!(packet["omitted"]["details"], "packet_byte_limit");
    assert_eq!(packet["summary_complete"], false);
}

#[test]
fn byte_limit_does_not_report_a_partial_omission_count_as_the_total() {
    let mut assessment = assessment();
    assessment["claims"]["pressure"]["statement"] = json!("x".repeat(3800));
    let names: Vec<_> = (0..10).map(|i| format!("reading_{i}")).collect();
    for name in &names {
        assessment["evidence"][name] = json!({"status":"available","availability_issues":[]});
    }
    assessment["arguments"]["experiment"]["dependencies"]["evidence"] = json!(names);
    let packet = |max_bytes| {
        AssessmentPacketBuilder::new(
            PacketLimits {
                max_bytes,
                max_evidence: 1,
                max_statement_bytes: 4096,
                ..Default::default()
            },
            None,
        )
        .unwrap()
        .build(&assessment, None, None)
        .unwrap()
    };
    let mut boundary = packet(65_536);
    assert_eq!(boundary["omitted"]["evidence"], 9);
    assert_eq!(boundary["evidence"].as_object().unwrap().len(), 1);
    boundary.as_object_mut().unwrap().remove("evidence");
    boundary["omitted"]["details"] = json!("packet_byte_limit");
    boundary["claims"]["pressure"] = json!({
        "status":"contested", "statement":assessment["claims"]["pressure"]["statement"], "prose_verified":false
    });
    // The one-digit counter fits exactly. Omitting the tenth row needs one more byte.
    let limit = serde_json::to_vec(&boundary).unwrap().len();
    let compact = packet(limit);
    assert!(compact.get("evidence").is_none());
    assert!(compact["omitted"].get("evidence").is_none());
    assert_eq!(compact["omitted"]["details"], "packet_byte_limit");
    assert_eq!(compact["summary_complete"], false);
    assert!(serde_json::to_vec(&compact).unwrap().len() <= limit);
    assert_eq!(packet(limit + 1)["omitted"]["evidence"], 10);
}

#[test]
fn truncated_availability_qualifications_cannot_establish_a_definite_negative() {
    use eal_runtime::model_context::ModelContextBuilder;
    let mut assessment = assessment();
    assessment["evidence"]["trial"] = json!({
        "status":"unavailable",
        "availability_issues":["predicate_not_met","stale_observation"]
    });
    let builder = AssessmentPacketBuilder::new(
        PacketLimits {
            max_availability_issues: 1,
            ..Default::default()
        },
        None,
    )
    .unwrap();
    let packet = builder.build(&assessment, None, None).unwrap();
    assert_eq!(
        packet["evidence"]["trial"]["availability_issues"],
        json!(["predicate_not_met"])
    );
    assert_eq!(packet["omitted"]["availability_issues"], 1);
    assert_eq!(packet["summary_complete"], false);
    let registered = json!({
        "assessment_id":"stored", "assessed_at":"2026-10-24T12:00:00Z",
        "claim":"pressure", "status":"contested", "packet":packet
    });
    let context = ModelContextBuilder::new().build(&registered).unwrap();
    assert_eq!(context["evidence"]["trial"]["requirements"], "unresolved");
    assert_eq!(context["omitted"]["availability_issues"], 1);
}

#[test]
fn complete_availability_reasons_preserve_measured_and_unresolved_outcomes() {
    use eal_runtime::model_context::ModelContextBuilder;
    for (status, issues, expected) in [
        ("available", json!([]), "met"),
        ("unavailable", json!(["predicate_not_met"]), "not_met"),
        ("unavailable", json!([]), "unresolved"),
        (
            "unavailable",
            json!(["predicate_not_met", "tool_error"]),
            "unresolved",
        ),
    ] {
        let mut assessment = assessment();
        assessment["evidence"]["trial"] = json!({"status":status,"availability_issues":issues});
        let packet = AssessmentPacketBuilder::default()
            .build(&assessment, None, None)
            .unwrap();
        assert_eq!(packet["omitted"], json!({}));
        assert_eq!(packet["summary_complete"], true);
        let context = ModelContextBuilder::new()
            .build(&json!({
                "assessment_id":"stored", "assessed_at":"2026-10-24T12:00:00Z",
                "claim":"pressure", "status":"contested", "packet":packet
            }))
            .unwrap();
        assert_eq!(context["evidence"]["trial"]["requirements"], expected);
    }
}

#[test]
fn unknown_availability_reasons_fail_instead_of_disappearing_in_projection() {
    for issue in [
        json!("newer_qualification"),
        json!(false),
        json!(null),
        json!(17),
        json!({"raw":"private"}),
    ] {
        let mut assessment = assessment();
        assessment["evidence"]["trial"] = json!({
            "status":"unavailable", "availability_issues":["predicate_not_met",issue]
        });
        let error = AssessmentPacketBuilder::default()
            .build(&assessment, None, None)
            .unwrap_err();
        assert!(error.contains("unknown value"));
        assert!(!error.contains("private"));
    }
}

#[test]
fn exhausted_native_assessment_preserves_incomplete_through_packet_context_and_fallback() {
    use eal_core::{
        ExecutionLimits, canonical, composition, evaluation,
        methods::{MethodContract, MethodError, NativeMethodIdentity, default_registry},
    };
    use eal_runtime::model_context::ModelContextBuilder;
    const SOURCE: &str = "language \"EAL/4\"\nenvironment lab {\n require true\n}\ntool instrument {\n version \"1\"\n}\nevidence sample {\n tool instrument\n kind bounded\n environment lab\n max_age 60\n input {}\n require needed == 17\n}\nreasoning calculation {\n method \"example/bounded/1\"\n rationale \"The calculation supports this bounded result when completed.\"\n require completed == true\n}\nclaim bounded_result {\n statement \"The calculation establishes the requested result.\"\n environment lab\n}\nargument calculation_route = [evidence sample] via calculation => bounded_result\n";
    const NOW: &str = "2026-10-24T12:00:00Z";
    let limits = ExecutionLimits {
        formal_arguments: 16,
        ..Default::default()
    };
    let contract = MethodContract::native(
        "example/bounded/1",
        "bounded",
        json!({"type":"object","properties":{"needed":{"type":"integer"}},"required":["needed"],"additionalProperties":false}),
        json!({"type":"object","properties":{},"additionalProperties":false}),
        json!({"type":"object","properties":{"completed":{"type":"boolean"}},"required":["completed"],"additionalProperties":false}),
        NativeMethodIdentity {
            version: "bounded-test/1".into(),
            artifact_sha256: "d".repeat(64),
        },
        |input, limits| {
            if input["needed"].as_u64().unwrap() > limits.formal_arguments as u64 {
                Err(MethodError::Incomplete(
                    "enumeration budget exhausted".into(),
                ))
            } else {
                Ok(json!({"completed":true}))
            }
        },
    );
    let registry = default_registry().with_method(contract).unwrap();
    let program = composition::compile(SOURCE, None, "", limits).unwrap();
    let context = json!({});
    let input = json!({});
    let value = json!({"needed":17});
    let request = json!({"evidence_id":"sample","environment":"lab","tool":"instrument","tool_version":"1","input":input,"context":context});
    let acquisition =
        json!({"tool":"instrument","tool_version":"1","input":input,"context":context});
    let digest = |value: &Value| canonical::canonical_digest(value, &program.limits).unwrap();
    let record = json!({"evidence_id":"sample","environment":"lab","tool":"instrument","tool_version":"1","source_digest":program.source_digest,"tool_binding_digest":"0".repeat(64),"evidence_kind":"bounded","environment_fingerprint":evaluation::environment_fingerprint("lab",&context,&program.limits).unwrap(),"input_digest":digest(&input),"input":input,"context":context,"acquisition_request_digest":digest(&acquisition),"acquisition_request":acquisition,"request_digest":digest(&request),"collected_at":NOW,"run_id":"bounded-observation","status":"ok","data_digest":digest(&value),"value":value});
    let mut assessment = evaluation::evaluate(
        &program,
        &json!({"sample":record}),
        NOW,
        &context,
        &registry,
        None,
    )
    .unwrap();
    assert_eq!(assessment["valid"], true, "{assessment}");
    assert_eq!(assessment["complete"], false);
    assert_eq!(
        assessment["arguments"]["calculation_route"]["reasoning_result"]["status"],
        "incomplete"
    );
    assessment["assessment_id"] = json!("bounded-assessment");
    let builder =
        AssessmentPacketBuilder::new(PacketLimits::default(), Some(registry.clone())).unwrap();
    let packet = builder.build(&assessment, None, None).unwrap();
    assert_eq!(packet["schema"], "EAL/assessment-packet/4");
    assert_eq!(packet["complete"], false);
    assert_eq!(
        packet["claims"]["bounded_result"]["assessment_complete"],
        false
    );
    assert_eq!(
        packet["arguments"]["calculation_route"]["method_result"]["status"],
        "incomplete"
    );
    let wrap = |packet: Value| json!({"assessment_id":"bounded-assessment","assessed_at":NOW,"claim":"bounded_result","status":assessment["claims"]["bounded_result"]["status"],"packet":packet});
    let model = ModelContextBuilder::new()
        .build(&wrap(packet.clone()))
        .unwrap();
    assert_eq!(model["complete"], false);
    assert_eq!(
        model["arguments"]["calculation_route"]["method_result"]["status"],
        "incomplete"
    );
    let mut contradictory = assessment.clone();
    contradictory["complete"] = json!(true);
    assert!(builder.build(&contradictory, None, None).is_err());
    for corruption in ["schema", "complete", "marker", "state"] {
        let mut malformed = packet.clone();
        match corruption {
            "schema" => malformed["schema"] = json!("EAL/assessment-packet/99"),
            "complete" => malformed["complete"] = json!(true),
            "marker" => {
                malformed["claims"]["bounded_result"]
                    .as_object_mut()
                    .unwrap()
                    .remove("assessment_complete");
            }
            _ => {
                malformed["arguments"]["calculation_route"]["method_result"]["status"] =
                    json!("uncontrolled")
            }
        }
        assert!(
            ModelContextBuilder::new().build(&wrap(malformed)).is_err(),
            "{corruption}"
        );
    }
    // Independently supplied long authored statements exercise the projection's
    // fallback without changing the computation's incomplete outcome.
    let mut large = assessment.clone();
    for index in 0..8 {
        large["claims"][format!("additional_{index}")] =
            json!({"status":"unsupported","statement":"Long authored qualification. ".repeat(150)});
    }
    let small = AssessmentPacketBuilder::new(
        PacketLimits {
            max_bytes: 4096,
            ..Default::default()
        },
        Some(registry),
    )
    .unwrap()
    .build(&large, None, None)
    .unwrap();
    assert_eq!(small["omitted"]["details"], "packet_byte_limit");
    assert_eq!(small["complete"], false);
    assert_eq!(
        small["claims"]["bounded_result"]["assessment_complete"],
        false
    );
    assert_eq!(
        ModelContextBuilder::new().build(&wrap(small)).unwrap()["complete"],
        false
    );
}

fn model_projection(packet: &Value) -> Result<Value, String> {
    eal_runtime::model_context::ModelContextBuilder::new().build(&json!({
        "assessment_id":"stored", "assessed_at":"2026-10-24T12:00:00Z",
        "claim":"pressure", "status":"contested", "packet":packet
    }))
}

#[test]
fn older_assessments_preserve_order_and_do_not_turn_an_unknown_test_into_a_negative() {
    let mut input = assessment();
    input["arguments"]["experiment"]["reasoning_result"]["predicates"] = json!([
        {"holds":true}, {"holds":false,"reason":"PRIVATE_observation"},
        {"comparable":false}, {"holds":false,"comparable":true}
    ]);
    let packet = AssessmentPacketBuilder::default()
        .build(&input, None, None)
        .unwrap();
    assert_eq!(packet["schema"], "EAL/assessment-packet/4");
    assert!(!packet.to_string().contains("PRIVATE_observation"));
    let context = model_projection(&packet).unwrap();
    assert_eq!(
        context["arguments"]["experiment"]["method_result"]["require_results"],
        json!(["met", "unresolved", "unresolved", "not_met"])
    );
}

#[test]
fn method_omission_counts_survive_byte_fitting_and_contradictory_packets_fail_admission() {
    let mut input = assessment();
    input["arguments"]["experiment"]["reasoning_result"]["predicates"] =
        json!(vec![json!({"holds":true,"comparable":true}); 18]);
    input["claims"]["pressure"]["statement"] = json!("x".repeat(3600));
    let build = |max_bytes| {
        AssessmentPacketBuilder::new(
            PacketLimits {
                max_bytes,
                max_statement_bytes: 4096,
                ..Default::default()
            },
            None,
        )
        .unwrap()
        .build(&input, None, None)
        .unwrap()
    };
    let compact = build(4096);
    assert!(serde_json::to_vec(&compact).unwrap().len() <= 4096);
    assert_eq!(compact["omitted"]["details"], "packet_byte_limit");
    let full = build(65536);
    for packet in [&compact, &full] {
        let context = model_projection(packet).unwrap();
        assert_eq!(context["omitted"]["method_requirements"], 2);
        assert_eq!(context["summary_complete"], false);
        assert_eq!(context["complete"], true);
    }
    let mut forged = full.clone();
    forged["summary_complete"] = json!(true);
    forged["omitted"] = json!({});
    assert!(model_projection(&forged).is_err());
    for (pointer, value) in [
        ("/omitted/method_requirements", json!(1)),
        (
            "/arguments/experiment/method_result/require_results/0",
            json!("arbitrary"),
        ),
        (
            "/arguments/experiment/method_result/require_results",
            json!(["met"]),
        ),
        ("/complete", Value::Null),
    ] {
        let mut forged = full.clone();
        *forged.pointer_mut(pointer).unwrap() = value;
        assert!(model_projection(&forged).is_err(), "{pointer}");
    }
}

#[test]
fn independent_link_and_output_limits_count_the_loss_at_every_section() {
    let mut input = assessment();
    let premises: Vec<_> = (0..17).map(|n| format!("p{n}")).collect();
    for p in &premises {
        input["claims"][p] = json!({"status":"supported","statement":"A premise."});
    }
    input["arguments"]["experiment"]["dependencies"]["premises"] = json!(premises);
    input["arguments"]["experiment"]["reasoning_result"]["details"] =
        json!({"authored":true,"mechanically_proved":false});
    let attackers: Vec<_> = (0..17).map(|n| format!("objection:reply{n}")).collect();
    input["objections"]["challenge"] = json!({"status":"defeated","target_kind":"claim","target":"pressure","attackers":attackers,"premises":premises});
    for n in 0..17 {
        input["objections"][format!("reply{n}")] =
            json!({"status":"active","target_kind":"objection","target":"challenge"});
    }
    let packet = AssessmentPacketBuilder::new(
        PacketLimits {
            max_outputs: 1,
            max_claims: 32,
            max_bytes: 65536,
            ..Default::default()
        },
        None,
    )
    .unwrap()
    .build(&input, Some(&["pressure".into()]), None)
    .unwrap();
    let context = model_projection(&packet).unwrap();
    assert_eq!(context["summary_complete"], false);
    assert_eq!(
        context["omitted"],
        json!({"argument_premises":1,"objection_premises":1,
       "objection_attackers":1,"method_outputs":1})
    );
    assert_eq!(
        context["objections"]["challenge"]["attackers"]
            .as_array()
            .unwrap()
            .len(),
        16
    );
}

#[test]
fn clipping_claim_references_counts_links_separately_from_whole_routes() {
    let mut input = assessment();
    input["arguments"]["second"] = input["arguments"]["experiment"].clone();
    input["claims"]["pressure"]["contested_arguments"] = json!(["experiment", "second"]);
    let packet = AssessmentPacketBuilder::new(
        PacketLimits {
            max_arguments: 1,
            ..Default::default()
        },
        None,
    )
    .unwrap()
    .build(&input, None, None)
    .unwrap();
    let context = model_projection(&packet).unwrap();
    assert_eq!(
        context["omitted"],
        json!({"related_arguments":1, "contested_arguments":1, "arguments":1})
    );
    assert_eq!(context["summary_complete"], false);
    assert_eq!(context["complete"], true);
}

#[test]
fn shared_and_cyclic_premises_keep_their_own_challenges_and_replies_once() {
    let mut input = assessment();
    input["claims"]["first"] = json!({"status":"unsupported","statement":"First premise."});
    input["claims"]["second"] = json!({"status":"unsupported","statement":"Second premise."});
    input["arguments"]["experiment"]["dependencies"]["premises"] = json!(["first"]);
    input["arguments"]["alternate"] = input["arguments"]["experiment"].clone();
    input["objections"]["challenge"] = json!({
        "target_kind":"claim","target":"first","status":"defeated","premises":["second"]
    });
    input["objections"]["reply"] = json!({
        "target_kind":"objection","target":"challenge","status":"active","evidence":["reply_source"]
    });
    input["evidence"]["reply_source"] = json!({"status":"available","availability_issues":[]});
    input["objections"]["other"] = json!({
        "target_kind":"claim","target":"second","status":"inactive","premises":["first"]
    });
    input["arguments"]["second_route"] = json!({
        "status":"unsupported","conclusion":"second","reasoning_result":{"status":"not_run","method":"structured/1"},"dependencies":{"premises":["first"]}
    });
    let packet = AssessmentPacketBuilder::default()
        .build(&input, Some(&["pressure".into()]), None)
        .unwrap();
    let context = model_projection(&packet).unwrap();
    for view in [&packet, &context] {
        assert_eq!(view["summary_complete"], true);
        assert_eq!(view["omitted"], json!({}));
        assert_eq!(view["objections"].as_object().unwrap().len(), 3);
        assert_eq!(view["objections"]["reply"]["target"], "challenge");
        assert_eq!(view["objections"]["other"]["target"], "second");
        assert_eq!(view["arguments"]["second_route"]["conclusion"], "second");
        assert_eq!(view["evidence"]["reply_source"]["status"], "available");
    }
}

#[test]
fn indirect_challenges_lost_to_count_or_byte_limits_disclose_the_loss() {
    let mut input = assessment();
    input["claims"]["premise"] = json!({"status":"unsupported","statement":"A disputed premise."});
    input["arguments"]["experiment"]["dependencies"]["premises"] = json!(["premise"]);
    for n in 0..48 {
        input["objections"][format!("challenge_{n}")] = json!({
            "target_kind":"claim","target":"premise","status":"active","evidence":["trial"]
        });
    }
    for (max_objections, max_bytes, missed) in [(48, 65_536, 0), (2, 65_536, 46), (48, 4096, 48)] {
        let packet = AssessmentPacketBuilder::new(
            PacketLimits {
                max_objections,
                max_bytes,
                ..Default::default()
            },
            None,
        )
        .unwrap()
        .build(&input, Some(&["pressure".into()]), None)
        .unwrap();
        let context = model_projection(&packet).unwrap();
        for view in [&packet, &context] {
            assert_eq!(view["complete"], true);
            assert_eq!(view["summary_complete"], missed == 0);
            assert_eq!(
                view["objections"].as_object().map_or(0, |o| o.len()),
                48 - missed
            );
            if missed != 0 {
                assert_eq!(view["omitted"]["objections"], missed);
            }
            if max_bytes == 4096 {
                assert_eq!(view["omitted"]["details"], "packet_byte_limit");
            }
        }
    }
}

#[test]
fn current_context_requires_navigation_and_qualifications_even_at_the_byte_limit() {
    let full = AssessmentPacketBuilder::default()
        .build(&assessment(), None, None)
        .unwrap();
    for (group, key) in [
        ("", "assessment_id"),
        ("", "objections"),
        ("/claims/pressure", "status"),
        ("/claims/pressure", "statement"),
        ("/claims/pressure", "prose_verified"),
    ] {
        let mut malformed = full.clone();
        malformed
            .pointer_mut(group)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove(key);
        assert!(model_projection(&malformed).is_err(), "{key}");
    }
    let mut malformed = full;
    malformed["claims"]["pressure"]["statement"] = Value::Null;
    assert!(model_projection(&malformed).is_err());
    malformed["summary_complete"] = json!(false);
    malformed["omitted"] = json!({"details":"packet_byte_limit"});
    malformed.as_object_mut().unwrap().remove("objections");
    assert!(model_projection(&malformed).is_ok());
    malformed["claims"]["pressure"]
        .as_object_mut()
        .unwrap()
        .remove("prose_verified");
    assert!(model_projection(&malformed).is_err());
}

#[test]
fn exact_traversal_limits_distinguish_the_last_reachable_node_from_a_cut() {
    // Each step adds a claim and an argument. Exactly 128 steps fill both
    // the packet's argument traversal and the 256-node observation traversal.
    let mut input = assessment();
    let mut claim = "pressure".to_string();
    for n in 0..129 {
        let route = format!("route_{n}");
        input["arguments"][&route] = input["arguments"]["experiment"].clone();
        input["arguments"][&route]["conclusion"] = json!(claim);
        input["claims"][&claim]["contested_arguments"] = json!([route]);
        if n < 128 {
            let next = format!("premise_{n}");
            input["claims"][&next] = json!({"status":"contested","statement":"A premise."});
            input["arguments"][route]["dependencies"]["premises"] = json!([next]);
            claim = next;
        }
    }
    input["arguments"]
        .as_object_mut()
        .unwrap()
        .remove("experiment");
    let build = |input: &Value| {
        AssessmentPacketBuilder::new(
            PacketLimits {
                max_claims: 128,
                max_arguments: 128,
                max_bytes: 262_144,
                ..Default::default()
            },
            None,
        )
        .unwrap()
        .build(input, Some(&["pressure".into()]), None)
        .unwrap()
    };
    let cut = build(&input);
    input["arguments"]["route_127"]["dependencies"]["premises"] = json!([]);
    let exact = build(&input);
    for view in [&cut, &model_projection(&cut).unwrap()] {
        assert_eq!(view["summary_complete"], false);
        assert_eq!(
            view["omitted"],
            json!({"arguments":1,"premise_traversal":1,"claim_dependency_routes":1})
        );
    }
    for view in [&exact, &model_projection(&exact).unwrap()] {
        assert_eq!(view["summary_complete"], true);
        assert_eq!(view["omitted"], json!({}));
    }
}

#[test]
fn annotated_routes_expose_only_checked_classifications_to_models() {
    use eal_runtime::model_context::ModelContextBuilder;

    let mut input = assessment();
    input["arguments"]["experiment"]["dependencies"]["reasoning"] = json!("W124");
    input["reasoning"]["W124"] = json!({"mode":"inductive","rationale":"PRIVATE_RATIONALE"});
    input["objections"]["UC1"] = json!({
        "status":"active","target_kind":"reasoning","target":"W124","role":"undercutter"
    });
    let builder = AssessmentPacketBuilder::default();
    let packet = builder.build(&input, None, None).unwrap();
    let registered = json!({"assessed_at":"2026-09-28T10:00:00Z","assessment_id":"stored",
        "claim":"pressure","status":"contested","packet":packet});
    let context = ModelContextBuilder::new().build(&registered).unwrap();
    assert_eq!(
        context["arguments"]["experiment"]["reasoning_mode"],
        "inductive"
    );
    assert_eq!(context["objections"]["UC1"]["role"], "undercutter");
    assert!(!context.to_string().contains("PRIVATE_RATIONALE"));

    for (source_path, packet_path, value) in [
        (
            "/reasoning/W124/mode",
            "/packet/arguments/experiment/reasoning_mode",
            json!("invented"),
        ),
        (
            "/objections/UC1/role",
            "/packet/objections/UC1/role",
            json!({"raw":"private"}),
        ),
        (
            "/objections/UC1/role",
            "/packet/objections/UC1/role",
            json!("rebuttal"),
        ),
        (
            "/arguments/experiment/reasoning_result/method",
            "/packet/arguments/experiment/method_result/method",
            json!("deductive/1"),
        ),
    ] {
        let mut forged = input.clone();
        *forged.pointer_mut(source_path).unwrap() = value.clone();
        assert!(builder.build(&forged, None, None).is_err(), "{source_path}");
        let mut forged = registered.clone();
        *forged.pointer_mut(packet_path).unwrap() = value;
        assert!(
            ModelContextBuilder::new().build(&forged).is_err(),
            "{packet_path}"
        );
    }
}
