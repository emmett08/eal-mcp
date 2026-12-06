//! Compare a retained assessment with the caller's minimum investigation scope.
use super::*;
use crate::requirements::Requirements;
use eal_core::planning::ClaimClosure;
use std::collections::{BTreeMap, BTreeSet};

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
        if required_evidence.is_empty()
            || required_evidence.len() > self.limits.declarations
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
            evidence.insert(id, json!({
                "requirements":requirements, "availability_issues":entry.get("availability_issues"),
                "depends_on":parents, "tool":declaration.tool,
                "provenance":provenance, "review_verdict":verdict
            }));
        }

        let covered = undeclared.is_empty()
            && disconnected.is_empty()
            && unresolved.is_empty()
            && missing_provenance.is_empty()
            && inconclusive_reviews.is_empty();
        let mut report = json!({
            "schema":"EAL/discovery-review/1",
            "collection_id":assessment["collection_id"],
            "assessment_id":assessment_id, "assessed_at":assessment["assessed_at"],
            "source_digest":program.source_digest, "context_fingerprint":assessment["context_fingerprint"],
            "method_registry_fingerprint":assessment["method_registry_fingerprint"],
            "claim":claim, "claim_status":assessment["claims"][claim]["status"],
            "assessment_complete":assessment["complete"] == true,
            "evidence_coverage":if covered { "covered" } else { "open" },
            "required_evidence":required, "undeclared_evidence":undeclared,
            "disconnected_evidence":disconnected, "unresolved_evidence":unresolved,
            "missing_provenance":missing_provenance, "inconclusive_reviews":inconclusive_reviews,
            "evidence":evidence,
            "scope":"Declared predicates at assessment time. Check omitted causes, source applicability and the inference separately."
        });
        include_routes(&mut report, &program, &plan.closure, &assessment);
        // A partial review could conceal the only unresolved challenge.
        eal_core::canonical::canonical_json_bytes(&report, &self.limits)?;
        Ok(report)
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

/// Keep the links an investigator needs to trace a gap back to a premise,
/// assumption, warrant or objection. Raw observations stay in the store.
fn include_routes(
    report: &mut Value,
    program: &Program,
    closure: &ClaimClosure,
    assessment: &Value,
) {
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
        report["arguments"][id] = json!({
            "status":assessment["arguments"][id]["status"], "conclusion":a.conclusion,
            "method_status":assessment["arguments"][id]["reasoning_result"]["status"],
            "binding":a.binding, "evidence":a.evidence, "premises":a.premises, "assumptions":a.assumptions,
            "reasoning":a.reasoning
        });
    }
    for id in &closure.assumptions {
        let a = &assessment["assumptions"][id];
        report["assumptions"][id] = json!({
            "status":a["status"], "time_status":a["time_status"], "validation":a["validation"]
        });
    }
    for id in &closure.reasoning {
        report["reasoning"][id] =
            json!({"method":program.reasoning[id].method,"backing":program.reasoning[id].backing});
    }
    for id in &closure.objections {
        let o = &program.objections[id];
        report["objections"][id] = json!({
            "status":assessment["objections"][id]["status"], "target_kind":o.target_kind,
            "target":o.target, "evidence":o.evidence, "premises":o.premises
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
