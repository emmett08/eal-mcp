//! Compare a retained assessment with the caller's minimum investigation scope.
use super::*;
use crate::requirements::Requirements;
use eal_core::planning::ClaimClosure;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct ReviewedAssessment {
    pub(super) program: Program,
    pub(super) assessment: Value,
    pub(super) report: Value,
}

impl ReasoningService {
    /// Inspect every planned predicate, including those on inactive objections.
    /// Coverage concerns the declared tests at the stored time. Only the caller
    /// can decide whether those tests distinguish the relevant explanations.
    pub fn review_discovery(
        &self,
        source: &str,
        claim: &str,
        assessment_id: &str,
        required_evidence: &[String],
    ) -> Result<Value, String> {
        if required_evidence.is_empty() {
            return Err("Supply a non-empty, bounded list of required evidence identifiers".into());
        }
        Ok(self
            .reviewed_assessment(source, claim, assessment_id, required_evidence)?
            .report)
    }

    // Both operations must use the same source snapshot, retained result and
    // interpretation of evidence. Only revision advice permits no inventory.
    pub(super) fn reviewed_assessment(
        &self,
        source: &str,
        claim: &str,
        assessment_id: &str,
        required_evidence: &[String],
    ) -> Result<ReviewedAssessment, String> {
        if required_evidence.len() > self.limits.declarations
            || required_evidence.iter().any(|id| id.trim().is_empty())
        {
            return Err("Supply a non-empty, bounded list of required evidence identifiers".into());
        }
        let program = self.parse(source)?;
        let assessment = self.explain(assessment_id, None)?;
        if assessment["source_digest"] != program.source_digest
            || assessment["method_registry_fingerprint"] != self.methods.fingerprint()
        {
            return Err(
                "Discovery review requires the assessed source, imports and method registry".into(),
            );
        }
        if assessment["valid"] != true {
            return Err("Discovery review requires a valid assessment".into());
        }
        let plan = EvidencePlanner::new_with_registry(&program, &self.methods)?.plan(claim)?;
        let required: BTreeSet<_> = required_evidence.iter().collect();
        let mut undeclared = vec![];
        let mut disconnected = vec![];
        for id in &required {
            if !program.evidence.contains_key(*id) {
                undeclared.push(*id);
            } else if !plan.closure.evidence.contains(*id) {
                disconnected.push(*id);
            }
        }

        let collection = self.assessed_collection(&assessment)?;
        let records = crate::packets::collection_records(&assessment, collection.as_ref())?;
        let mut evidence = BTreeMap::new();
        let mut missing_provenance = vec![];
        let mut inconclusive_reviews = vec![];
        let mut unresolved = vec![];
        for id in &plan.closure.evidence {
            let declaration = &program.evidence[id];
            let entry = assessment["evidence"][id]
                .as_object()
                .ok_or("Stored assessment lacks planned evidence status")?;
            let requirements = Requirements::classify(entry, false);
            if requirements == Requirements::Unresolved {
                unresolved.push(id);
            }
            let record = records.and_then(|r| r.get(id)).filter(|record| {
                // A blocked dependency may leave a receipt that was never assessed.
                entry
                    .get("run_id")
                    .and_then(Value::as_str)
                    .is_some_and(|run| !run.is_empty() && record["run_id"] == run)
            });
            let provenance = record
                .filter(|_| declaration.tool.is_some())
                .and_then(observation_identity);
            if required.contains(id) && provenance.is_none() {
                missing_provenance.push(id);
            }
            let verdict = if declaration.kind == "scoped_review" {
                admitted_verdict(entry, record)?
            } else {
                None
            };
            if verdict == Some("inconclusive") {
                inconclusive_reviews.push(id);
            }
            let parents: BTreeSet<_> = declaration.bindings.iter().map(|b| &b.evidence).collect();
            // Name fields the investigator can inspect even when acquisition
            // failed. Expressions need the full declaration for interpretation.
            let fields: Vec<_> = declaration
                .predicates
                .iter()
                .filter(|p| p.expression.is_none() && !p.path.is_empty())
                .map(|p| &p.path)
                .collect();
            evidence.insert(id, json!({
                "check_fields":fields, "other_predicate_count":declaration.predicates.len() - fields.len(),
                "requirements":requirements, "availability_issues":entry.get("availability_issues"),
                "depends_on":parents, "tool":declaration.tool,
                "provenance":provenance, "review_verdict":verdict
            }));
        }

        let mut report = json!({
            "schema":"EAL/discovery-review/1",
            "collection_id":assessment["collection_id"],
            "assessment_id":assessment_id, "assessed_at":assessment["assessed_at"],
            "source_digest":program.source_digest, "context_fingerprint":assessment["context_fingerprint"],
            "method_registry_fingerprint":assessment["method_registry_fingerprint"],
            "claim":claim, "claim_status":assessment["claims"][claim]["status"],
            "assessment_complete":assessment["complete"] == true,
            "required_evidence":required, "undeclared_evidence":undeclared,
            "disconnected_evidence":disconnected, "unresolved_evidence":unresolved,
            "missing_provenance":missing_provenance, "inconclusive_reviews":inconclusive_reviews,
            "evidence":evidence,
            "scope":"Declared predicates at assessment time. Check omitted causes, source applicability and the inference separately."
        });
        let unresolved_methods = include_routes(&mut report, &program, &plan.closure, &assessment);
        let covered = undeclared.is_empty()
            && disconnected.is_empty()
            && unresolved.is_empty()
            && missing_provenance.is_empty()
            && inconclusive_reviews.is_empty()
            && unresolved_methods.is_empty();
        report["unresolved_methods"] = json!(unresolved_methods);
        report["evidence_coverage"] = json!(if covered { "covered" } else { "open" });
        // A partial review could conceal the only unresolved challenge.
        eal_core::canonical::canonical_json_bytes(&report, &self.limits)?;
        Ok(ReviewedAssessment {
            program,
            assessment,
            report,
        })
    }
}

/// A successful acquisition can still be stale or fail a predicate. The report
/// shows those issues separately and never copies the collector's payload.
fn observation_identity(record: &Value) -> Option<Value> {
    if record["status"] != "ok" {
        return None;
    }
    let mut identity = json!({"origin_run_id":record["origin_run_id"]});
    for key in [
        "run_id",
        "tool_version",
        "tool_binding_digest",
        "input_digest",
        "data_digest",
        "collected_at",
    ] {
        identity[key] = json!(record[key].as_str().filter(|v| !v.is_empty())?);
    }
    Some(identity)
}

fn admitted_verdict<'a>(
    entry: &serde_json::Map<String, Value>,
    record: Option<&'a Value>,
) -> Result<Option<&'a str>, String> {
    // Older assessments predate review_verdict. Admission precedes predicate
    // evaluation, so even an unreadable predicate can have an admitted verdict.
    let stored = entry.get("review_verdict").and_then(Value::as_str);
    let admitted = entry
        .get("availability_issues")
        .and_then(Value::as_array)
        .is_some_and(|issues| {
            issues
                .iter()
                .all(|issue| issue == "predicate_not_met" || issue == "predicate_unresolved")
        });
    if !admitted {
        if stored.is_some() || Requirements::classify(entry, false) != Requirements::Unresolved {
            return Err("Cannot establish admission of the stored scoped review".into());
        }
        return Ok(None);
    }
    let verdict = record.and_then(|r| r["value"]["verdict"].as_str());
    if !matches!(verdict, Some("supported" | "rejected" | "inconclusive"))
        || (stored.is_some() && stored != verdict)
    {
        return Err("Scoped review verdict missing or inconsistent with its observation".into());
    }
    Ok(verdict)
}

/// A completed method can compute a false result. Failures before that
/// comparison (such as invalid inputs or missing outputs) leave a question open.
fn method_issue(
    result: &Value,
    predicate_count: usize,
    requires_binding: bool,
) -> Option<&'static str> {
    match result["status"].as_str() {
        // The evaluator skips a route when its prerequisites do not hold.
        // Missing or undecidable evidence on that route is checked separately.
        Some("not_run") => return None,
        Some("supported") => (),
        Some("incomplete") => return Some("incomplete_method"),
        _ => return Some("unusable_method"),
    }
    if result["method"] == "grounded/1"
        && !matches!(
            result["details"]["verification"]["status"].as_str(),
            Some("pass" | "fail")
        )
    {
        return Some("unresolved_verification");
    }
    if requires_binding && !result["binding"]["holds"].is_boolean() {
        return Some("unresolved_binding");
    }
    let Some(predicates) = result["predicates"].as_array() else {
        return Some("unresolved_method_predicate");
    };
    if predicates.len() != predicate_count || !predicates.iter().all(decidable) {
        return Some("unresolved_method_predicate");
    }
    None
}

fn decidable(predicate: &Value) -> bool {
    Requirements::method_predicate(predicate) != Requirements::Unresolved
}

/// Keep the links an investigator needs to trace a gap back to a premise,
/// assumption, warrant or objection. Raw observations stay in the store.
fn include_routes(
    report: &mut Value,
    program: &Program,
    closure: &ClaimClosure,
    assessment: &Value,
) -> Vec<String> {
    let mut unresolved = Vec::new();
    for group in [
        "claims",
        "arguments",
        "assumptions",
        "reasoning",
        "objections",
    ] {
        report[group] = json!({});
    }
    for id in &closure.claims {
        report["claims"][id] = assessment["claims"][id]["status"].clone();
    }
    for id in &closure.arguments {
        let a = &program.arguments[id];
        let method = &program.reasoning[&a.reasoning];
        let result = &assessment["arguments"][id]["reasoning_result"];
        let issue = method_issue(
            result,
            method.predicates.len(),
            program.claims[&a.conclusion].proposition.is_some() && method.transfer.is_none(),
        );
        if issue.is_some() {
            unresolved.push(id.clone());
        }
        let verification = if method.method == "grounded/1" {
            result["details"]["verification"]["status"].as_str()
        } else {
            None
        };
        report["arguments"][id] = json!({
            "status":assessment["arguments"][id]["status"], "conclusion":a.conclusion,
            "method_status":result["status"], "method_issue":issue,
            "binding_holds":result["binding"]["holds"].as_bool(),
            "verification_status":verification,
            "binding":a.binding, "evidence":a.evidence, "premises":a.premises, "assumptions":a.assumptions,
            "reasoning":a.reasoning
        });
        for q in program.qualifiers_for(a) {
            report["qualifiers"][&q.name] = assessment["qualifiers"][&q.name].clone();
        }
    }
    for id in &closure.assumptions {
        let a = &assessment["assumptions"][id];
        report["assumptions"][id] = json!({
            "status":a["status"], "time_status":a["time_status"], "validation":a["validation"]
        });
    }
    for id in &closure.reasoning {
        let reasoning = &program.reasoning[id];
        report["reasoning"][id] = json!({"method":reasoning.method,"backing":reasoning.backing});
        if let Some(mode) = reasoning.mode {
            report["reasoning"][id]["mode"] = json!(mode);
        }
    }
    for id in &closure.objections {
        let o = &program.objections[id];
        report["objections"][id] = json!({
            "status":assessment["objections"][id]["status"], "target_kind":o.target_kind,
            "target":o.target, "evidence":o.evidence, "premises":o.premises
        });
        if let Some(role) = o.role {
            report["objections"][id]["role"] = json!(role);
        }
    }
    unresolved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inconclusive_verification_is_distinct_from_a_failed_check() {
        let mut result = json!({"method":"grounded/1", "status":"supported", "predicates":[],
            "binding":{"status":"unsupported","holds":false},
            "details":{"verification":{"status":"unknown"}}});
        assert_eq!(
            method_issue(&result, 0, true),
            Some("unresolved_verification")
        );
        result["details"]["verification"]["status"] = json!("fail");
        assert_eq!(method_issue(&result, 0, true), None);
        result["binding"] = json!({"status":"unsupported"});
        assert_eq!(method_issue(&result, 0, true), Some("unresolved_binding"));
        result["status"] = json!("incomplete");
        assert_eq!(method_issue(&result, 0, true), Some("incomplete_method"));
    }

    #[test]
    fn legacy_negative_method_predicates_require_reassessment() {
        let mut result = json!({"status":"supported","predicates":[{"holds":false}]});
        assert_eq!(
            method_issue(&result, 1, false),
            Some("unresolved_method_predicate")
        );
        result["predicates"][0]["holds"] = json!(true);
        assert_eq!(method_issue(&result, 1, false), None);
    }

    #[test]
    fn historical_assessments_recover_only_admitted_judgements() {
        let observation = json!({"value":{"verdict":"inconclusive"}});
        for issue in ["predicate_not_met", "predicate_unresolved"] {
            let legacy = json!({"status":"unavailable","availability_issues":[issue]});
            let entry = legacy.as_object().unwrap();
            assert_eq!(
                admitted_verdict(entry, Some(&observation)).unwrap(),
                Some("inconclusive")
            );
            assert!(admitted_verdict(entry, None).is_err());
        }
        let stale = json!({"status":"unavailable","availability_issues":["stale_observation"]});
        assert_eq!(
            admitted_verdict(stale.as_object().unwrap(), Some(&observation)).unwrap(),
            None
        );
        let current = json!({"availability_issues":[], "review_verdict":"rejected"});
        assert!(admitted_verdict(current.as_object().unwrap(), Some(&observation)).is_err());
    }
}
