//! Test conclusion, warrant and route scope against independent support.
#[path = "../../../tests/native_case.rs"]
mod native_case;
use eal_core::{
    ExecutionLimits, composition, evaluation, methods::default_registry, parse,
    planning::EvidencePlanner, semantic::Program, semantic_format, validation,
};
use native_case::{NOW, SOURCE, observation};
use serde_json::{Value, json};

const EXTRA: &str = r#"
evidence certificate {
 tool reader
 kind test
 environment lab
 max_age 60
 input {"sample":2}
 require valid
}
reasoning fallback {
 method "structured/1"
 rationale "A second inspection supports this result independently."
}
argument second = [evidence observed] via fallback => working
qualifier Q1 : applicability {
 statement "The certificate covers this measurement."
 target argument support
 evidence [certificate]
}
"#;
fn compile(text: &str) -> Program {
    composition::compile(text, None, "", ExecutionLimits::default()).unwrap()
}
fn assess(text: &str, valid: Option<bool>) -> Value {
    let p = compile(text);
    let context = json!({"site":"bench"});
    let mut records =
        json!({"observed":observation(text,"observed",&context,json!({"passed":true}))});
    if let Some(v) = valid {
        records["certificate"] = observation(text, "certificate", &context, json!({"valid":v}));
    }
    let result = evaluation::evaluate_default(&p, &records, NOW, &context).unwrap();
    assert_eq!(result["valid"], true, "{}", result["diagnostics"]);
    result
}

#[test]
fn targets_do_not_leak_between_alternatives_or_warrants() {
    for (target, working, downstream) in [
        ("argument support", true, true),
        ("claim working", false, false),
        ("reasoning measured", true, false),
    ] {
        let source = format!("{SOURCE}{EXTRA}").replace(
            "argument support\n evidence",
            &format!("{target}\n evidence"),
        );
        let p = compile(&source);
        let plan = EvidencePlanner::new(&p)
            .unwrap()
            .plan("downstream")
            .unwrap();
        assert_eq!(plan.evidence_ids(), ["observed", "certificate"]);
        assert_eq!(plan.qualifiers["Q1"].evidence, ["certificate"]);
        for valid in [Some(true), None, Some(false), Some(true)] {
            let result = assess(&source, valid);
            let ok = valid == Some(true);
            assert_eq!(
                result["qualifiers"]["Q1"]["status"],
                if ok { "satisfied" } else { "unavailable" }
            );
            assert_eq!(result["arguments"]["support"]["locally_usable"], ok);
            assert_eq!(
                result["claims"]["working"]["status"] == "supported",
                ok || working
            );
            assert_eq!(
                result["claims"]["downstream"]["status"] == "supported",
                ok || downstream
            );
        }
    }
}

#[test]
fn declaration_alone_has_no_evidential_force_and_formats_both_ways() {
    for kind in ["strength", "scope", "interpretation"] {
        let text = format!(
            "{SOURCE}qualifier qualifier : {kind} {{\n statement \"Only this bench.\"\n target claim working\n}}\n"
        );
        let mut p = compile(&text);
        let before =
            semantic_format::executable_digest(&compile(SOURCE), default_registry()).unwrap();
        assert_ne!(
            before,
            semantic_format::executable_digest(&p, default_registry()).unwrap()
        );
        assert!(
            parse(&text)
                .unwrap()
                .equivalent_to(&parse(&semantic_format::format_default(&p).unwrap()).unwrap())
        );
        let result = assess(&text, None);
        assert_eq!(result["qualifiers"]["qualifier"]["status"], "declared");
        assert_eq!(result["claims"]["working"]["status"], "supported");
        let empty =
            evaluation::evaluate_default(&p, &json!({}), NOW, &json!({"site":"bench"})).unwrap();
        assert_eq!(empty["claims"]["working"]["status"], "unsupported");
        p.authored = None;
        assert_eq!(
            compile(&semantic_format::format_default(&p).unwrap()).qualifiers,
            p.qualifiers
        );
    }
    let legacy = SOURCE.replace("working", "qualifier");
    assert!(validation::validate_default(&compile(&legacy)).is_empty());
    assert!(assess(SOURCE, None).get("qualifiers").is_none());
}

#[test]
fn ill_formed_or_misbound_limits_fail() {
    let text = format!("{SOURCE}{EXTRA}");
    for (from, to, code) in [
        ("evidence [certificate]", "", "missing_qualifier_evidence"),
        ("applicability", "strength", "unexpected_qualifier_evidence"),
        (
            "[certificate]",
            "[observed, observed]",
            "duplicate_qualifier_evidence",
        ),
        ("[certificate]", "[working]", "unknown_reference"),
        (
            "target argument support",
            "target claim support",
            "unknown_reference",
        ),
        (
            "The certificate covers this measurement.",
            " ",
            "empty_statement",
        ),
    ] {
        let errors = validation::validate_default(&compile(&text.replace(from, to)));
        assert!(errors.iter().any(|d| d.code == code), "{code}: {errors:?}");
    }
    assert!(parse(&text.replace("applicability", "plausible")).is_err());
    assert!(parse(&text.replace("target argument support", "target assumption support")).is_err());
    let cross = text.replace(
        "kind test\n environment lab\n max_age 60\n input {\"sample\":2}",
        "kind test\n environment field\n max_age 60\n input {\"sample\":2}",
    );
    let p = compile(&(cross + "environment field {\n require true\n}\n"));
    assert!(
        validation::validate_default(&p)
            .iter()
            .any(|d| d.code == "environment_mismatch")
    );
}

#[test]
fn pattern_bindings_preserve_target_and_guard() {
    let text = format!(
        "{SOURCE}pattern useLimit(c: claim, e: evidence) {{\n qualifier Q : scope {{\n statement \"For the observed case.\"\n target claim c\n evidence [e]\n }}\n}}\napply local = useLimit(c = working, e = observed)\n"
    );
    let p = compile(&text);
    assert!(validation::validate_default(&p).is_empty());
    assert_eq!(p.qualifiers["local.Q"].target, "working");
    assert_eq!(p.qualifiers["local.Q"].evidence, ["observed"]);
}
