//! Advice from the assessed dependency graph. Never copy free-text diagnostics,
//! input values or method outputs into a suggestion.
use super::{Advice, Program};
use crate::{packets::shape::bounded, requirements::Requirements};
use eal_core::{
    evaluation::{AvailabilityIssue, PredicateIssue},
    semantic::Predicate,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

fn ids(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn entries(value: &Value) -> impl Iterator<Item = (&str, &Value)> {
    value
        .as_object()
        .into_iter()
        .flatten()
        .map(|(id, item)| (id.as_str(), item))
}

struct Finding {
    rule: &'static str,
    finding: &'static str,
    action: &'static str,
    verify: &'static str,
}

impl Finding {
    fn at(&self, kind: &str, id: &str, observed: Value) -> Value {
        json!({
            "rule":self.rule, "target":{"kind":kind, "id":id}, "basis":"observed",
            "finding":self.finding, "action":self.action, "verify":self.verify,
            "observed":observed
        })
    }
}

pub(super) fn analyse(program: &Program, review: &Value, assessment: &Value, out: &mut Advice) {
    let claim = review["claim"].as_str().expect("reviewed claim");
    inventory(claim, review, out);
    let mut needs = support_dependencies(program, review);
    let positive = ancestors(claim, &needs);
    let mut gaps = scope(review, &needs, out);
    observations(
        program, review, assessment, &positive, &mut needs, &mut gaps, out,
    );
    for (id, a) in entries(&review["arguments"]) {
        let predicates = &assessment["arguments"][id]["reasoning_result"]["predicates"];
        if method(id, a, predicates, positive.contains(id), out) {
            gaps.insert(id);
        }
    }
    objections(program, review, needs, gaps, out);
}

fn inventory(claim: &str, review: &Value, out: &mut Advice) {
    if review["assessment_complete"] != true {
        out.push(1, Finding {
            rule: "assessment_incomplete",
            finding: "At least one computation remains incomplete in this assessment.",
            action: "Inspect the retained explanation for the interrupted step and its limit. Preserve the unresolved conclusion.",
            verify: "Reassess within an adequate authorised budget and check completion before interpreting the result."
        }.at("claim", claim, json!({"assessment_complete":false})));
    }
    for id in ids(&review["undeclared_evidence"]) {
        out.push(1, Finding {
            rule: "undeclared_evidence",
            finding: "The independent inventory names an observation absent from the source.",
            action: "Check its identity and relevance. Declare the observation and its role if needed, or document a justified correction to the inventory.",
            verify: "Validate and plan again. Check the observation against the intended source and deployed revision."
        }.at("evidence", id, json!({"declared":false})));
    }
    for id in ids(&review["disconnected_evidence"]) {
        out.push(1, Finding {
            rule: "disconnected_evidence",
            finding: "The requested observation lies outside the selected claim's dependencies.",
            action: "Identify which premise, assumption, warrant or objection depends on it. Connect it only if the inference requires it.",
            verify: "Inspect the revised plan and test whether changing the observation affects the intended inference."
        }.at("evidence", id, json!({"connected":false})));
    }
}

type Dependencies<'a> = BTreeMap<&'a str, Vec<&'a str>>;

fn support_dependencies<'a>(program: &'a Program, review: &'a Value) -> Dependencies<'a> {
    // Declaration names are unique in a validated programme. Trace positive
    // requirements separately from data flow. Reading a value through bind
    // does not require the source predicate to hold. A rival's failed prediction
    // may be the expected result and needs no change to the argument.
    let mut needs: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (id, _) in entries(&review["arguments"]) {
        let a = &program.arguments[id];
        needs.entry(&a.conclusion).or_default().push(id);
        let inputs = needs.entry(id).or_default();
        inputs.push(&a.reasoning);
        inputs.extend(
            a.evidence
                .iter()
                .chain(&a.premises)
                .chain(&a.assumptions)
                .map(String::as_str),
        );
    }
    for (id, _) in entries(&review["reasoning"]) {
        needs.insert(
            id,
            program.reasoning[id]
                .backing
                .iter()
                .map(String::as_str)
                .collect(),
        );
    }
    for (id, _) in entries(&review["assumptions"]) {
        needs.insert(id, vec![&program.assumptions[id].validation]);
    }
    needs
}

fn ancestors<'a>(claim: &'a str, needs: &Dependencies<'a>) -> BTreeSet<&'a str> {
    let mut positive = BTreeSet::new();
    let mut todo = vec![claim];
    while let Some(id) = todo.pop() {
        if positive.insert(id) {
            todo.extend(needs.get(id).into_iter().flatten().copied());
        }
    }
    positive
}

fn scope<'a>(review: &'a Value, needs: &Dependencies<'_>, out: &mut Advice) -> BTreeSet<&'a str> {
    let mut gaps = BTreeSet::new();
    for (id, status) in entries(&review["claims"]) {
        if status == "out_of_scope" {
            gaps.insert(id);
            out.push(1, Finding {
                rule: "claim_scope", finding: "The claim falls outside the assessed environment.",
                action: "Check deployment and context against the intended scope. Qualify transfer to a different environment separately.",
                verify: "Reassess in the intended context and retain an out-of-scope control."
            }.at("claim", id, json!({"status":status})));
        } else if !needs.contains_key(id) {
            gaps.insert(id);
            out.push(2, Finding {
                rule: "unsupported_premise", finding: "No argument has this claim as its conclusion.",
                action: "If it matters to the decision, supply a justified argument with testable assumptions or leave the claim open.",
                verify: "Check the proposed inference against a rival that predicts the same symptom."
            }.at("claim", id, json!({"status":status})));
        }
    }
    for (id, a) in entries(&review["assumptions"]) {
        if a["status"] == "out_of_scope"
            || matches!(a["time_status"].as_str(), Some("not_started" | "expired"))
        {
            gaps.insert(id);
            out.push(1, Finding {
                rule: "assumption_scope", finding: "The assumption falls outside its environment or validity interval.",
                action: "Check applicability to this incident and time. Obtain fresh validation before extending the assumption.",
                verify: "Test both sides of the applicability boundary with the relevant context and time."
            }.at("assumption", id, json!({"status":a["status"],"time_status":a["time_status"],"validation":a["validation"]})));
        }
    }
    gaps
}

const FIELD_LIMIT: usize = 8;
fn direct_fields(predicates: &[Predicate]) -> impl Iterator<Item = &str> {
    predicates
        .iter()
        .filter(|p| {
            p.expression.is_none() && p.path.len() <= 128 && bounded(Some(&json!(p.path))).is_some()
        })
        .map(|p| p.path.as_str())
}

// Only disclose paths already named by direct tests in the assessed source.
// Expressions may contain literals. Older results may have no failure list,
// in which case the number of omitted details is unknown.
fn predicate_details(predicates: &[Predicate], stored: &Value) -> (Vec<Value>, Option<usize>) {
    let Some(failures) = stored.as_array() else {
        return (Vec::new(), None);
    };
    let fields: BTreeSet<_> = direct_fields(predicates).collect();
    let shown: Vec<_> = failures
        .iter()
        .filter_map(|failure| {
            let path = failure["path"].as_str()?;
            let issue = PredicateIssue::parse(failure["issue"].as_str()?)?;
            fields
                .contains(path)
                .then(|| json!({"path":path,"issue":issue}))
        })
        .take(FIELD_LIMIT)
        .collect();
    let omitted = failures.len() - shown.len();
    (shown, Some(omitted))
}

fn observations<'a>(
    program: &'a Program,
    review: &'a Value,
    assessment: &Value,
    positive: &BTreeSet<&str>,
    needs: &mut Dependencies<'a>,
    gaps: &mut BTreeSet<&'a str>,
    out: &mut Advice,
) {
    let missing: BTreeSet<_> = ids(&review["missing_provenance"]).collect();
    for (id, e) in entries(&review["evidence"]) {
        let issues: BTreeSet<_> = ids(&e["availability_issues"])
            .filter_map(AvailabilityIssue::parse)
            .collect();
        // A failed or undefined predicate can still leave readable data.
        // Follow bind only when an unavailable parent actually blocks the
        // child. Otherwise an unrelated parent test could become the supposed
        // explanation for an inactive objection.
        let blocked = if issues.contains(&AvailabilityIssue::DependencyUnavailable) {
            let inputs = needs.entry(id).or_default();
            for binding in &program.evidence[id].bindings {
                let parent = &review["evidence"][&binding.evidence];
                if ids(&parent["availability_issues"])
                    .filter_map(AvailabilityIssue::parse)
                    .any(|issue| {
                        !matches!(
                            issue,
                            AvailabilityIssue::PredicateNotMet
                                | AvailabilityIssue::PredicateUnresolved
                        )
                    })
                {
                    inputs.push(&binding.evidence);
                }
            }
            !inputs.is_empty()
        } else {
            false
        };
        let (failures, omitted) = predicate_details(
            &program.evidence[id].predicates,
            &assessment["evidence"][id]["predicate_failures"],
        );
        let mut observed = json!({"requirements":e["requirements"], "issues":issues,
            "predicate_failures":failures, "predicate_failures_omitted":omitted,
            "tool":e["tool"], "required_provenance_missing":missing.contains(id)});
        if e["requirements"] == "unresolved" && !blocked {
            gaps.insert(id);
            let checks = &program.evidence[id].predicates;
            let fields: Vec<_> = direct_fields(checks).take(FIELD_LIMIT).collect();
            observed["check_fields_omitted"] = json!(checks.len() - fields.len());
            observed["check_fields"] = json!(fields);
            out.push(1, unresolved(&issues).at("evidence", id, observed.clone()));
        } else if e["requirements"] == "not_met" && positive.contains(id) {
            out.push(2, Finding {
                rule: "retain_negative_evidence",
                finding: "A comparable observation fails a requirement on a support route.",
                action: "Retain the negative result. Identify the prediction it contradicts and qualify the affected inference. Other routes may still support the claim.",
                verify: "Compare this observation with a case meeting the original condition. Check which explanations survive each result."
            }.at("evidence", id, observed.clone()));
        }
        if missing.contains(id)
            && (e["requirements"] != "unresolved" || program.evidence[id].tool.is_none())
        {
            gaps.insert(id);
            out.push(1, Finding {
                rule: "missing_provenance",
                finding: "This inventory entry lacks a matching tool observation.",
                action: "Trace derived values to their measured inputs. Name and obtain the required observations from the intended source.",
                verify: "Match the request, revision, measurement time and receipt to the new assessment."
            }.at("evidence", id, observed));
        }
        if e["review_verdict"] == "inconclusive" {
            gaps.insert(id);
            out.push(1, Finding {
                rule: "inconclusive_review",
                finding: "The scoped reviewer could not settle the question.",
                action: "Inspect the review criterion and reasons. Obtain the missing information and request another review.",
                verify: "Check the new judgement and its scope even if a predicate on the earlier verdict passed."
            }.at("evidence", id, json!({"review_verdict":"inconclusive"})));
        }
    }
}

fn objections<'a>(
    program: &'a Program,
    review: &'a Value,
    mut needs: Dependencies<'a>,
    gaps: BTreeSet<&'a str>,
    out: &mut Advice,
) {
    for (id, _) in entries(&review["objections"]) {
        let o = &program.objections[id];
        needs.insert(
            id,
            o.evidence
                .iter()
                .chain(&o.premises)
                .map(String::as_str)
                .collect(),
        );
    }
    // Visit each dependency once, retaining one witness per affected node.
    // A gap on one alternative need not explain inactivity on its own.
    let mut users: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (user, inputs) in needs {
        for input in inputs {
            users.entry(input).or_default().push(user);
        }
    }
    let mut witness = BTreeMap::new();
    let mut queue: VecDeque<_> = gaps.into_iter().map(|id| (id, id)).collect();
    while let Some((id, gap)) = queue.pop_front() {
        if let std::collections::btree_map::Entry::Vacant(entry) = witness.entry(id) {
            entry.insert(gap);
            queue.extend(users.get(id).into_iter().flatten().map(|&user| (user, gap)));
        }
    }
    for (id, o) in entries(&review["objections"]) {
        let mut observed = json!({"status":o["status"],"target_kind":o["target_kind"],"target":o["target"],"example_gap":witness.get(id)});
        if let Some(role) = o.get("role") {
            observed["role"] = role.clone();
        }
        if o["status"] == "inactive" && witness.contains_key(id) {
            out.push(2, Finding {
                rule: "inactive_objection_gap",
                finding: "The objection is inactive and at least one supporting dependency has an open check.",
                action: "Trace the named gap through the objection's supporting dependencies. Check the rival prediction before excluding it.",
                verify: "Reassess the objection, replies and affected conclusion with the gap resolved."
            }.at("objection", id, observed));
        } else if o["status"] == "active" || o["status"] == "undecided" {
            out.push(2, Finding {
                rule: "live_objection",
                finding: "An objection is active or undecided.",
                action: "Preserve the challenge. Compare the competing predictions and identify an observation that distinguishes them.",
                verify: "Check the challenged declaration, replies and any independent support after reassessment."
            }.at("objection", id, observed));
        }
    }
}

fn unresolved(issues: &BTreeSet<AvailabilityIssue>) -> Finding {
    use AvailabilityIssue::*;
    let action = if issues.contains(&OutOfScope) {
        "Check the required environment and incident identity before collecting."
    } else if issues.contains(&StaleObservation) {
        "Obtain an observation within the applicable time window. Preserve the original measurement time."
    } else if issues.contains(&PredicateUnresolved) {
        "Inspect the expression, fields, types and units. Preserve any separately measured negative while resolving the undefined comparison."
    } else if issues.contains(&ToolError) {
        "Inspect the failed acquisition and access limits. Establish what ran before retrying under changed conditions."
    } else if issues.contains(&InvalidObservation) {
        "Check the request, binding, source identity, timestamps and integrity of the record before relying on it."
    } else if issues.contains(&DependencyUnavailable) {
        "Inspect the parent inputs and binding paths. Resolve the first unavailable value before retrying."
    } else if issues.contains(&MissingObservation) {
        "Obtain the missing observation for this incident and deployed revision. If access is blocked, record what was tried and the next query."
    } else {
        "Inspect the retained explanation and declaration. Establish whether the comparison was possible."
    };
    Finding {
        rule: "resolve_evidence",
        finding: "The assessment could not settle this evidence requirement.",
        action,
        verify: "Reassess with the applicable inputs and distinguish an unmet condition from an unresolved check.",
    }
}

fn method(id: &str, a: &Value, predicates: &Value, positive: bool, out: &mut Advice) -> bool {
    let mut failed = None;
    let mut unresolved = None;
    for (index, predicate) in predicates.as_array().into_iter().flatten().enumerate() {
        match Requirements::method_predicate(predicate) {
            Requirements::Met => (),
            Requirements::NotMet => {
                failed.get_or_insert(index);
            }
            Requirements::Unresolved => {
                unresolved.get_or_insert(index);
            }
        }
    }
    let observed = json!({"method_issue":a["method_issue"], "method_status":a["method_status"],
        "first_failed_index":failed, "first_unresolved_index":unresolved, "binding_holds":a["binding_holds"],
        "verification_status":a["verification_status"]});
    if !a["method_issue"].is_null() {
        out.push(1, Finding {
            rule: "resolve_method",
            finding: "The retained method result leaves a check unresolved.",
            action: "Inspect the method status, input binding, computation limits and any undefined comparison. Keep separately established negative results.",
            verify: "Reassess and inspect each original requirement, including any unresolved comparison."
        }.at("argument", id, observed.clone()));
    }
    if positive
        && (failed.is_some() || a["binding_holds"] == false || a["verification_status"] == "fail")
    {
        out.push(2, Finding {
            rule: "retain_method_result",
            finding: "A method comparison, bound result or verification failed on a support route.",
            action: "Retain the adverse result. Inspect its scope and qualify the inference without relaxing the original condition.",
            verify: "Compare a passing control with the adverse case under the same method and requirements."
        }.at("argument", id, observed));
    }
    !a["method_issue"].is_null()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn method_advice_preserves_measured_failure_alongside_undefined_and_legacy_results() {
        let a = json!({"method_issue":"unresolved_method_predicate","method_status":"supported"});
        let checks = json!([
            {"holds":true},
            {"holds":false,"reason":"private diagnostic"},
            {"holds":false,"comparable":false},
            {"holds":false,"comparable":true}
        ]);
        let mut advice = Advice::new(5);
        assert!(method("route", &a, &checks, true, &mut advice));
        let items: Vec<_> = advice.items.values().collect();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["rule"], "resolve_method");
        assert_eq!(items[0]["observed"]["first_unresolved_index"], 1);
        assert_eq!(items[1]["rule"], "retain_method_result");
        assert_eq!(items[1]["observed"]["first_failed_index"], 3);
        assert!(!json!(items).to_string().contains("private diagnostic"));
    }

    #[test]
    fn freshness_and_acquisition_failure_need_different_remedies() {
        let stale = unresolved(&BTreeSet::from([AvailabilityIssue::StaleObservation]));
        assert!(stale.action.contains("original measurement time"));
        let failed = unresolved(&BTreeSet::from([AvailabilityIssue::ToolError]));
        assert!(failed.action.contains("failed acquisition"));
    }

    #[test]
    fn evidence_detail_is_bounded_and_only_identifies_declared_comparisons() {
        let declarations = [Predicate {
            path: "pressure".into(),
            operator: "==".into(),
            expected: json!("private"),
            expression: None,
        }];
        let mut stored = vec![
            json!({"path":"private","issue":"not_met"}),
            json!({"path":"","issue":"invalid_expression"}),
            json!({"path":"pressure","issue":"private"}),
        ];
        let item = json!({"path":"pressure","issue":"not_met","detail":"private"});
        stored.extend(vec![item; 10]);
        let (shown, omitted) = predicate_details(&declarations, &json!(stored));
        assert_eq!(shown, vec![json!({"path":"pressure","issue":"not_met"}); 8]);
        assert_eq!(omitted, Some(5));
        assert_eq!(
            predicate_details(&declarations, &Value::Null),
            (vec![], None)
        );
    }
}
