//! Declaration annotations retain authored intent through expansion and formatting.
use eal_core::{
    CoreError, ExecutionLimits, ObjectionRole, ReasoningMode, composition, parse,
    semantic::Program, semantic_format,
};

const BODY: &str = r#"environment lab {
  require site == "bench"
}
tool simulator {
  version "1"
}
context environment lab, tool simulator, kind test, max_age 60 {
  evidence G1 {
    input {"relay": "open"}
    require running == false
  }
  evidence G2 {
    input {"check": "alternate_feed"}
    require present == true
  }
}
reasoning W124 : counterfactual {
  method "structured/1"
  rationale "Opening the relay in the model removes the pump's only supply."
}
claim C1 {
  statement "The pump would have stopped had the relay opened."
  environment lab
}
argument ARG1 = [evidence G1] via W124 => C1
objection UC1 : undercutter = [evidence G2] -x> reasoning W124
"#;

fn compile(source: &str) -> Program {
    composition::compile(source, None, "", ExecutionLimits::default()).unwrap()
}

#[test]
fn authored_and_direct_semantic_formatters_keep_typed_annotations() {
    let source = format!("language \"EAL/4\"\n{BODY}");
    let authored = parse(&source).unwrap();
    let formatted = authored.format_with_limits(Default::default()).unwrap();
    assert!(formatted.contains("reasoning W124 : counterfactual {"));
    assert!(formatted.contains("objection UC1 : undercutter ="));
    let mut program = compile(&source);
    assert_eq!(
        program.reasoning["W124"].mode,
        Some(ReasoningMode::Counterfactual)
    );
    assert_eq!(
        program.objections["UC1"].role,
        Some(ObjectionRole::Undercutter)
    );
    let expected = semantic_format::semantic_ir(&program).unwrap();
    assert_eq!(expected["reasoning"]["W124"]["mode"], "counterfactual");
    assert_eq!(expected["objections"]["UC1"]["role"], "undercutter");
    program.authored = None;
    let output = semantic_format::format_default(&program).unwrap();
    assert_eq!(
        semantic_format::semantic_ir(&compile(&output)).unwrap(),
        expected
    );
}

#[test]
fn pattern_expansion_qualifies_names_but_keeps_each_annotation() {
    let source = format!(
        "language \"EAL/4\"\npattern trial() {{\n{BODY}}}\napply first = trial()\napply second = trial()\n"
    );
    let program = compile(&source);
    let output = semantic_format::format_default(&program).unwrap();
    let reparsed = compile(&output);
    for instance in ["first", "second"] {
        let warrant = format!("{instance}.W124");
        let challenge = &reparsed.objections[&format!("{instance}.UC1")];
        assert_eq!(
            reparsed.reasoning[&warrant].mode,
            Some(ReasoningMode::Counterfactual)
        );
        assert_eq!(challenge.role, Some(ObjectionRole::Undercutter));
        assert_eq!(challenge.target, warrant);
    }
}

#[test]
fn annotation_words_remain_legal_names_and_unannotated_json_is_sparse() {
    let body = BODY
        .replace(" : counterfactual", "")
        .replace(" : undercutter", "")
        .replace("W124", "counterfactual")
        .replace("UC1", "undercutter");
    let source = format!("language \"EAL/4\"\n{body}");
    let program = compile(&source);
    let json = serde_json::to_value(&program).unwrap();
    assert!(json["reasoning"]["counterfactual"].get("mode").is_none());
    assert!(json["objections"]["undercutter"].get("role").is_none());
    let restored: Program = serde_json::from_value(json).unwrap();
    assert_eq!(restored.reasoning["counterfactual"].mode, None);
    assert_eq!(restored.objections["undercutter"].role, None);
    semantic_format::format_default(&restored).unwrap();
}

#[test]
fn wrong_vocabulary_points_to_the_offending_identifier_before_expansion() {
    for (original, invalid, expected) in [
        ("counterfactual", "undercutter", "UNKNOWN_REASONING_MODE"),
        ("undercutter", "deductive", "UNKNOWN_OBJECTION_ROLE"),
    ] {
        let body = BODY.replace(original, invalid);
        let source = format!("language \"EAL/4\"\npattern unused() {{\n{body}}}\n");
        let CoreError::Structure {
            code,
            span,
            message,
        } = parse(&source).unwrap_err()
        else {
            panic!("Expected an annotation diagnostic");
        };
        assert_eq!(code, expected);
        assert_eq!(&source[span.start.byte..span.end.byte], invalid);
        assert!(message.contains(invalid), "{message}");
    }
}

#[test]
fn annotations_require_one_unqualified_word_on_a_permitted_declaration() {
    for (original, malformed) in [
        (": counterfactual", ":"),
        (": counterfactual", ": model.counterfactual"),
        (": undercutter", ": undercutter : rebuttal"),
        (": undercutter", ": \"undercutter\""),
        ("claim C1", "claim C1 : deductive"),
    ] {
        let body = BODY.replace(original, malformed);
        let source = format!("language \"EAL/4\"\n{body}");
        assert!(
            matches!(parse(&source), Err(CoreError::Recognition(_))),
            "{malformed}"
        );
    }
}
