//! Named meanings are scoped references, independent of evidential support.
use eal_core::{
    ExecutionLimits, composition, evaluation, methods::default_registry, parse, semantic::Program,
    semantic_format, validation,
};
use serde_json::json;

fn compile(source: &str) -> Program {
    composition::compile(source, None, "", ExecutionLimits::default()).unwrap()
}

fn expect_error(source: &str, code: &str) {
    let errors = validation::validate_default(&compile(source));
    assert!(
        errors.iter().any(|d| d.code == code),
        "{source}\n{errors:?}"
    );
}

const CASE: &str = r#"language "EAL/4"
definition rule {
  statement "A deterministic decision rule assigns one action to each observation."
  definitions [action, observation]
}
definition action {
  statement "An action is an operation the engineer can perform."
}
definition observation {
  statement "An observation is a value available before the choice."
}
environment lab {
  require mode == "trial"
}
tool read_contract {
  version "1"
}
evidence inputs {
  tool read_contract
  kind observation
  environment lab
  max_age 60
  require decision_at_zero
  require decision_at_one
}
assumption domain {
  statement "Observations 0 and 1 each require a decision."
  definitions [observation]
  environment lab
  validate inputs
}
reasoning totality {
  method "structured/1"
  rationale "A rule must assign an action to every observation in its domain."
  definitions [rule, action]
}
claim incomplete {
  statement "The assignment δ(1) = b alone leaves the rule incomplete."
  definitions [rule]
  environment lab
}
argument check = [assumptions domain] via totality => incomplete
"#;

#[test]
fn all_definition_references_survive_authored_and_direct_formatting() {
    let mut p = compile(CASE);
    assert_eq!(p.definitions["rule"].definitions, ["action", "observation"]);
    assert_eq!(p.assumptions["domain"].definitions, ["observation"]);
    assert_eq!(p.reasoning["totality"].definitions, ["rule", "action"]);
    assert_eq!(p.claims["incomplete"].definitions, ["rule"]);
    assert!(p.reasoning["totality"].backing.is_empty());
    assert!(p.arguments["check"].evidence.is_empty());
    let formatted = semantic_format::format_default(&p).unwrap();
    assert!(
        parse(CASE)
            .unwrap()
            .equivalent_to(&parse(&formatted).unwrap())
    );
    p.authored = None;
    let direct = compile(&semantic_format::format_default(&p).unwrap());
    assert_eq!(direct.definitions, p.definitions);
}

#[test]
fn assessment_retains_terms_without_satisfying_an_unverified_assumption() {
    let p = compile(CASE);
    let result = evaluation::evaluate_default(
        &p,
        &json!({}),
        "2026-12-21T12:00:00Z",
        &json!({"mode": "trial"}),
    )
    .unwrap();
    assert_eq!(result["claims"]["incomplete"]["status"], "unsupported");
    assert_eq!(result["definitions"], json!(p.definitions));
    assert_eq!(
        result["definition_references"],
        json!({
            "domain": ["observation"], "totality": ["rule", "action"], "incomplete": ["rule"]
        })
    );
}

#[test]
fn changing_a_definition_changes_the_programme_digest() {
    let digest =
        |source| semantic_format::executable_digest(&compile(source), default_registry()).unwrap();
    assert_ne!(
        digest(CASE),
        digest(&CASE.replace("before the choice", "after the choice"))
    );
}

#[test]
fn imported_names_resolve_in_their_declaring_scope() {
    let resolver = |_: &str| Ok(CASE.to_owned());
    let source = r#"language "EAL/4"
import "terms.eal" as terms
definition action {
  statement "An action is a physical intervention."
}
module local {
  definition intervention {
    statement "An intervention is an action prescribed by the rule."
    definitions [action, terms.rule]
  }
}
"#;
    let mut p = composition::compile(
        source,
        Some(&resolver),
        "main.eal",
        ExecutionLimits::default(),
    )
    .unwrap();
    let errors = validation::validate_default(&p);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        p.definitions["local.intervention"].definitions,
        ["action", "terms.rule"]
    );
    assert_eq!(
        p.definitions["terms.rule"].definitions,
        ["terms.action", "terms.observation"]
    );
    assert_eq!(p.claims["terms.incomplete"].definitions, ["terms.rule"]);
    assert_eq!(
        p.assumptions["terms.domain"].definitions,
        ["terms.observation"]
    );
    assert_eq!(
        p.reasoning["terms.totality"].definitions,
        ["terms.rule", "terms.action"]
    );
    p.definitions["terms.rule"].statement.push_str(" Edited.");
    assert!(
        validation::validate_default(&p)
            .iter()
            .any(|d| d.code == "stale_pattern_expansion"
                && d.declaration.as_deref() == Some("terms.rule"))
    );
}

#[test]
fn imported_terms_cannot_silently_acquire_the_callers_meaning() {
    let source = r#"language "EAL/4"
definition X {
  statement "X denotes the set of actions."
}
import "terms.eal" as terms
"#;
    let resolver = |_: &str| {
        Ok(r#"language "EAL/4"
definition B {
  statement "B is a subset of X."
  definitions [X]
}
"#
        .to_owned())
    };
    let p = composition::compile(
        source,
        Some(&resolver),
        "main.eal",
        ExecutionLimits::default(),
    )
    .unwrap();
    assert!(
        validation::validate_default(&p)
            .iter()
            .any(|d| d.code == "unknown_reference" && d.actual.as_deref() == Some("terms.X"))
    );
}

#[test]
fn pattern_instances_keep_definition_references_local() {
    let source = r#"language "EAL/4"
pattern terms() {
  definition X {
    statement "X is the set of states."
  }
  definition B {
    statement "B is a subset of X."
    definitions [X]
  }
}
apply first = terms()
apply second = terms()
"#;
    let p = compile(source);
    let errors = validation::validate_default(&p);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(p.definitions["first.B"].definitions, ["first.X"]);
    assert_eq!(p.definitions["second.B"].definitions, ["second.X"]);
}

#[test]
fn skipped_local_definitions_cannot_be_replaced_by_global_names() {
    let source = r#"language "EAL/4"
definition X {
  statement "X is the global domain."
}
pattern terms(xs: evidence[]) {
  when xs {
    definition X {
      statement "X is the local domain."
    }
  }
  definition B {
    statement "B is a subset of X."
    definitions [X]
  }
}
apply pair = terms(xs = [])
"#;
    expect_error(source, "unknown_reference");
}

#[test]
fn existing_identifiers_remain_legal_without_definitions() {
    let source = r#"language "EAL/4"
environment definition {
  require definitions == true
}
claim definitions {
  statement "The test passed."
  environment definition
}
"#;
    let p = compile(source);
    assert!(p.definitions.is_empty());
    assert!(p.claims["definitions"].definitions.is_empty());
    let json = serde_json::to_value(&p).unwrap();
    assert!(json.get("definitions").is_none());
    assert!(json["claims"]["definitions"].get("definitions").is_none());
    let restored: Program = serde_json::from_value(json).unwrap();
    semantic_format::format_default(&restored).unwrap();
}

#[test]
fn malformed_declarations_and_lists_fail_before_composition() {
    for body in [
        "",
        "statement \"a\"\nstatement \"b\"",
        "statement \"a\"\ndefinitions []",
        "statement \"a\"\ndefinitions [b]\ndefinitions [c]",
        "statement \"a\"\ndefinitions [head(b)]",
    ] {
        let source = format!("language \"EAL/4\"\ndefinition a {{\n{body}\n}}\n");
        assert!(parse(&source).is_err(), "{source}");
    }
    assert!(parse(&CASE.replace("assumptions domain", "definitions rule")).is_err());
}

#[test]
fn definitions_require_meaning_and_acyclic_links_to_distinct_definitions() {
    for (names, code) in [
        ("missing", "unknown_reference"),
        ("inputs", "unknown_reference"),
        ("action, action", "duplicate_definition_reference"),
        ("rule", "definition_cycle"),
    ] {
        expect_error(&CASE.replace("action, observation", names), code);
    }
    expect_error(
        &CASE.replace(
            "definition action {",
            "definition action {\ndefinitions [rule]",
        ),
        "definition_cycle",
    );
    expect_error(
        "language \"EAL/4\"\ndefinition a {\nstatement \" \"\n}\n",
        "empty_statement",
    );
}

#[test]
fn definitions_share_the_namespace_but_cannot_receive_argument_ranks() {
    expect_error(
        &format!("{CASE}tool rule {{\nversion \"1\"\n}}\n"),
        "duplicate_symbol",
    );
    expect_error(
        &format!("{CASE}rank rule 10 reviewed \"check\"\n"),
        "formal_target_kind",
    );
}

#[test]
fn definitions_cannot_supply_support_or_backing() {
    expect_error(&CASE.replace("assumptions domain", ""), "empty_argument");
    for support in ["assumptions rule", "evidence rule", "premises rule"] {
        expect_error(
            &CASE.replace("assumptions domain", support),
            "unknown_reference",
        );
    }
    expect_error(
        &CASE.replace("definitions [rule, action]", "backing [rule]"),
        "unknown_reference",
    );
}
