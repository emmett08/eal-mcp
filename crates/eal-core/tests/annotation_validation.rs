//! Role classification applies to resolved targets. Modes never select a computation.
use eal_core::{
    ExecutionLimits, ReasoningMode, composition, describe_annotations, evaluation, methods,
    planning::EvidencePlanner,
    semantic::{Diagnostic, Program},
    validation,
};
use serde_json::json;

const SOURCE: &str = include_str!("support/evaluation.eal");
const EXAMPLE: &str = include_str!("../../../examples/objection-roles.eal");

fn compile(source: &str) -> Program {
    composition::compile(source, None, "", ExecutionLimits::default()).unwrap()
}

fn diagnostics(source: &str) -> Vec<Diagnostic> {
    validation::validate_default(&compile(source))
}

#[test]
fn check_every_role_against_each_target_kind_and_claim_use() {
    let base = format!("{SOURCE}objection reply = [evidence observed] -x> claim working\n");
    for (target, allowed) in [
        ("assumption stable", "underminer"),
        ("reasoning method", "undercutter"),
        ("argument nested", "undercutter"),
        ("claim downstream", "rebuttal"),
        ("claim working", "underminer rebuttal"),
        ("objection reply", ""),
    ] {
        for role in ["underminer", "undercutter", "rebuttal", ""] {
            let label = if role.is_empty() {
                String::new()
            } else {
                format!(" : {role}")
            };
            let source = format!("{base}objection UM1{label} = [evidence observed] -x> {target}\n");
            let issues = diagnostics(&source);
            if role.is_empty() || allowed.split_whitespace().any(|s| s == role) {
                assert!(issues.is_empty(), "{role} {target}: {issues:?}");
            } else {
                assert_eq!(issues.len(), 1, "{role} {target}: {issues:?}");
                assert_eq!(issues[0].code, "objection_role_target");
                assert_eq!(issues[0].declaration.as_deref(), Some("UM1"));
                assert!(issues[0].span.is_some());
            }
        }
    }
}

#[test]
fn another_objection_can_use_a_claim_as_a_premise_but_self_reference_cannot() {
    let source = format!(
        "{SOURCE}objection challenge : underminer = [premises downstream] -x> claim downstream\n"
    );
    assert_eq!(diagnostics(&source)[0].code, "objection_role_target");
    let source = format!("{source}objection other = [premises downstream] -x> argument base\n");
    assert!(diagnostics(&source).is_empty());
}

#[test]
fn templates_check_target_kinds_before_use_and_premise_roles_after_expansion() {
    let source = r#"language "EAL/4"
pattern challenge(c: claim) {
  objection local : underminer = [premises c] -x> claim c
}
"#;
    assert!(diagnostics(source).is_empty());
    let invalid = source.replace("underminer", "undercutter");
    assert_eq!(diagnostics(&invalid)[0].code, "objection_role_target");
    let template = source.strip_prefix("language \"EAL/4\"\n").unwrap();
    let applied = format!("{SOURCE}{template}apply instance = challenge(c = downstream)\n");
    let issues = diagnostics(&applied);
    assert!(
        issues.iter().any(|d| d.code == "objection_role_target"
            && d.declaration.as_deref() == Some("instance.local")),
        "{issues:?}"
    );
    assert!(diagnostics(&applied.replace("c = downstream", "c = working")).is_empty());
}

#[test]
fn specialised_method_constraints_are_discoverable_and_use_the_resolved_method() {
    let supported = [
        ("abductive/1", "abductive"),
        ("analogical/1", "analogical"),
        ("causal/1", "causal"),
        ("counterfactual/1", "counterfactual"),
        ("deductive/1", "deductive"),
        ("finite_probability/1", "probabilistic"),
        ("inductive/1", "inductive"),
        ("temporal/1", "temporal"),
    ];
    let guide = describe_annotations(methods::default_registry());
    let constraints = &guide["reasoning_modes"]["method_constraints"];
    assert_eq!(constraints.as_object().unwrap().len(), supported.len());
    for (method, expected) in supported {
        assert_eq!(constraints[method], expected);
        for label in [
            format!(" : {expected}"),
            String::new(),
            " : practical".into(),
        ] {
            let source = format!(
                "language \"EAL/4\"\ncontext method \"{method}\" {{\nreasoning W124{label} {{\nrationale \"Bounded step.\"\n}}\n}}\n"
            );
            let issues = diagnostics(&source);
            if label == " : practical" {
                assert_eq!(issues.len(), 1, "{method}: {issues:?}");
                assert_eq!(issues[0].code, "reasoning_mode_mismatch");
                assert_eq!(issues[0].expected.as_deref(), Some(expected));
                assert_eq!(issues[0].actual.as_deref(), Some("practical"));
            } else {
                assert!(issues.is_empty(), "{method}: {issues:?}");
            }
        }
    }
    assert_eq!(ReasoningMode::for_method("deductive/2"), None);
}

#[test]
fn structured_support_preserves_each_mode_and_the_same_evidence_requirements() {
    let plan = |program: &Program| EvidencePlanner::new(program).unwrap().plan("C1").unwrap();
    let assess = |program: &Program| {
        evaluation::evaluate_default(program, &json!({}), "2026-01-01T00:00:00Z", &json!({}))
            .unwrap()
    };
    let original = compile(
        &EXAMPLE
            .replace(" : deductive", "")
            .replace(" : underminer", "")
            .replace(" : undercutter", "")
            .replace(" : rebuttal", ""),
    );
    let baseline = assess(&original);
    assert!(baseline["reasoning"]["W124"].get("mode").is_none());
    assert!(baseline["objections"]["UM1"].get("role").is_none());
    assert!(json!(plan(&original)).get("reasoning_modes").is_none());
    assert!(json!(plan(&original)).get("objection_roles").is_none());
    for &mode in ReasoningMode::ALL {
        let program = compile(&EXAMPLE.replace(": deductive", &format!(": {mode}")));
        let annotated = assess(&program);
        assert_eq!(annotated["valid"], true);
        assert_eq!(annotated["reasoning"]["W124"]["mode"], mode.as_str());
        assert_eq!(annotated["reasoning"]["W124"]["method"], "structured/1");
        assert_eq!(annotated["objections"]["UM1"]["role"], "underminer");
        assert_eq!(annotated["objections"]["UC1"]["role"], "undercutter");
        assert_eq!(annotated["objections"]["R1"]["role"], "rebuttal");
        assert_eq!(annotated["claims"], baseline["claims"]);
        assert_eq!(annotated["arguments"], baseline["arguments"]);
        assert_eq!(plan(&program).calls, plan(&original).calls);
    }
}
