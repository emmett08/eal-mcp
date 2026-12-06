//! Read-only, claim-specific advice about the inference in a retained assessment.
//! No suggestion is evidence, a changed assessment or authority to finish.
use super::{Program, ReasoningService, Value, json};
use crate::requirements::Requirements;
use eal_core::ExecutionLimits;
use std::collections::{BTreeMap, BTreeSet};

mod diagnostics;
mod routes;

pub const DEFAULT_MAX_SUGGESTIONS: usize = 20;
pub const MAX_SUGGESTIONS: usize = 100;

impl ReasoningService {
    /// Each necessary condition is a disjunction of *positive* evidence tests.
    /// All groups are required by the caller. Mere observation coverage is
    /// independent, including when a negative result rules out a rival.
    pub fn suggest_revisions(
        &self,
        source: &str,
        claim: &str,
        assessment_id: &str,
        required_evidence: &[String],
        necessary_conditions: &[Vec<String>],
        max_suggestions: usize,
    ) -> Result<Value, String> {
        if !(1..=MAX_SUGGESTIONS).contains(&max_suggestions) {
            return Err(format!(
                "max_suggestions must be between 1 and {MAX_SUGGESTIONS}"
            ));
        }
        let super::review::ReviewedAssessment {
            program,
            assessment,
            report,
        } = self.reviewed_assessment(source, claim, assessment_id, required_evidence)?;
        let conditions = normalise(&program, necessary_conditions)?;
        let mut advice = Advice::new(max_suggestions);
        if report["assessment_complete"] != true {
            advice.limit(
                "The retained computation is incomplete. Reassess before relying on the result.",
            );
        }
        let mut outcomes = BTreeMap::new();
        for id in conditions.iter().flatten() {
            let entry = assessment["evidence"][id]
                .as_object()
                .ok_or("Necessary condition lacks a retained evidence result")?;
            outcomes.insert(id.as_str(), Requirements::classify(entry, false));
        }
        let unmet = routes::analyse(&program, &report, &outcomes, &conditions, &mut advice)?;
        diagnostics::analyse(&program, &report, &assessment, &mut advice);

        let mut result = advice.finish(&program);
        for key in [
            "assessment_id",
            "collection_id",
            "assessed_at",
            "source_digest",
            "context_fingerprint",
            "method_registry_fingerprint",
            "claim",
            "claim_status",
            "assessment_complete",
            "required_evidence",
        ] {
            result[key] = report[key].clone();
        }
        // An empty inventory is useful during authoring, but it must never
        // masquerade as a successful independent discovery review.
        result["evidence_coverage"] = if required_evidence.is_empty() {
            json!("no_inventory")
        } else {
            report["evidence_coverage"].clone()
        };
        result["necessary_conditions"] = json!(conditions);
        result["condition_results"] = json!(outcomes);
        result["unmet_condition_indices"] = json!(unmet);
        fit_report(result, &self.limits)
    }
}

fn check_record_budget(report: &Value, limits: &ExecutionLimits) -> Result<(), String> {
    crate::record::bounded_json_bytes(report, limits, "Revision report exceeds the byte budget")
        .map(drop)
}

/// Keep the largest whole prefix that fits. Never shorten identities or drop
/// the caller conditions to make space. The encoded size grows with each
/// additional item, including when the omission count loses a digit.
fn fit_report(mut report: Value, limits: &ExecutionLimits) -> Result<Value, String> {
    report["report_budget_limited"] = json!(false);
    if check_record_budget(&report, limits).is_ok() {
        return Ok(report);
    }
    report["report_budget_limited"] = json!(true);
    report["suggestions_complete"] = json!(false);
    let Value::Array(items) = report["suggestions"].take() else {
        return Err("Missing revision suggestions".into());
    };
    let total = report["omitted_suggestions"]
        .as_u64()
        .expect("generated count")
        + items.len() as u64;
    let mut low = 0;
    // Switching the limit flag to true saves one byte. Only use that
    // representation when at least one whole suggestion was removed.
    let mut high = items.len().checked_sub(1).ok_or(
        "Revision identities and conditions exceed the report budget even without suggestions",
    )?;
    report["suggestions"] = json!([]);
    report["omitted_suggestions"] = json!(total);
    check_record_budget(&report, limits)
        .map_err(|e| format!("Revision identities and conditions exceed the report budget: {e}"))?;
    while low < high {
        let mid = low + (high - low).div_ceil(2);
        report["suggestions"] = Value::Array(items[..mid].to_vec());
        report["omitted_suggestions"] = json!(total - mid as u64);
        if check_record_budget(&report, limits).is_ok() {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    report["suggestions"] = Value::Array(items.into_iter().take(low).collect());
    report["omitted_suggestions"] = json!(total - low as u64);
    Ok(report)
}

fn normalise(program: &Program, groups: &[Vec<String>]) -> Result<Vec<Vec<String>>, String> {
    let mut remaining = program.limits.declarations;
    let mut unique = BTreeSet::new();
    for group in groups {
        if group.is_empty() {
            return Err(
                "Each necessary_conditions group must name at least one evidence declaration"
                    .into(),
            );
        }
        remaining = remaining
            .checked_sub(group.len())
            .ok_or("Too many necessary condition references for the declaration budget")?;
        let mut alternatives = BTreeSet::new();
        for id in group {
            if !program.evidence.contains_key(id) {
                return Err(format!("Unknown necessary evidence condition {id:?}"));
            }
            alternatives.insert(id.clone());
        }
        unique.insert(alternatives.into_iter().collect::<Vec<_>>());
    }
    Ok(unique.into_iter().collect())
}

/// Retain only the requested prefix, even when many declarations exhibit
/// the same problem. Ties preserve deterministic traversal order.
struct Advice {
    max: usize,
    total: usize,
    items: BTreeMap<(u8, usize), Value>,
    limits: BTreeSet<String>,
}

impl Advice {
    fn new(max: usize) -> Self {
        Self {
            max,
            total: 0,
            items: BTreeMap::new(),
            limits: BTreeSet::new(),
        }
    }

    fn push(&mut self, priority: u8, item: Value) {
        self.push_with(priority, || item);
    }

    // A dense graph can produce many witnesses. Materialise only those
    // that can still enter the returned prefix.
    fn push_with(&mut self, priority: u8, item: impl FnOnce() -> Value) {
        self.total += 1;
        if self.items.len() == self.max
            && self
                .items
                .last_key_value()
                .is_some_and(|((p, _), _)| *p <= priority)
        {
            return;
        }
        self.items.insert((priority, self.total), item());
        if self.items.len() > self.max {
            self.items.pop_last();
        }
    }

    fn limit(&mut self, reason: &str) {
        self.limits.insert(reason.into());
    }

    fn finish(self, program: &Program) -> Value {
        let omitted = self.total - self.items.len();
        let suggestions: Vec<_> = self
            .items
            .into_iter()
            .map(|((priority, _), mut item)| {
                item["priority"] = json!(priority);
                item["target"]["location"] = location(program, &item["target"]);
                item
            })
            .collect();
        json!({
            "schema":"EAL/revision-advice/1",
            "advisory_only":true,
            "analysis_complete":self.limits.is_empty(),
            "analysis_limits":self.limits,
            "suggestions_complete":self.limits.is_empty() && omitted == 0,
            "omitted_suggestions":omitted,
            "suggestions":suggestions,
            "scope":"Retained evidence at assessment time, declared routes and supplied conditions only. A complete analysis can miss an implicit assumption or an unmodelled cause. Advice cannot authorise completion.",
            "independent_checks":[
                "Which assumption would change this conclusion if false? Check it against the deployed revision and scope. Encode indispensable checks explicitly.",
                "Which rival or combination of causes predicts the same observation? Seek a distinguishing record and reassess objections before attribution.",
                "For a proposed repair, check the incident path, the change on a failing case and a control that must still pass. Narrow the claim if the evidence supports less."
            ]
        })
    }
}

fn location(program: &Program, target: &Value) -> Value {
    let Some(id) = target["id"].as_str() else {
        return Value::Null;
    };
    // An undeclared inventory entry can share a name with a different kind.
    if target["kind"] == "evidence" && !program.evidence.contains_key(id) {
        return Value::Null;
    }
    let Some(span) = program.locations.get(id) else {
        return Value::Null;
    };
    json!({
        "file":program.source_files.get(id).filter(|s| !s.is_empty()),
        "line":span.start.line, "column":span.start.column,
        "end_line":span.end.line, "end_column":span.end.column,
        "generated":program.generated.iter().any(|name| name == id),
        "origin":program.arguments.get(id).and_then(|a| a.origin.as_ref())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_flag_cannot_save_a_byte_by_claiming_a_nonexistent_omission() {
        for items in [json!([]), json!([{"a":"check"}])] {
            let report = json!({
                "report_budget_limited":false, "suggestions_complete":false,
                "suggestions":items, "omitted_suggestions":0
            });
            let limits = ExecutionLimits {
                record_bytes: report.to_string().len() - 1,
                ..ExecutionLimits::default()
            };
            let result = fit_report(report, &limits);
            if items == json!([]) {
                assert!(result.is_err());
            } else {
                let bounded = result.unwrap();
                assert_eq!(bounded["report_budget_limited"], true);
                assert_eq!(bounded["omitted_suggestions"], 1);
                assert_eq!(bounded["suggestions"], json!([]));
            }
        }
    }

    #[test]
    fn encoding_limits_keep_a_whole_prefix_and_count_all_omissions() {
        let report = json!({
            "assessment_id":"keep", "suggestions_complete":false,
            "suggestions":[{"a":"x".repeat(64)},{"b":"y".repeat(64)},{"c":true}],
            "omitted_suggestions":7
        });
        let limits = ExecutionLimits {
            record_bytes: 205,
            ..ExecutionLimits::default()
        };
        let bounded = fit_report(report.clone(), &limits).unwrap();
        check_record_budget(&bounded, &limits).unwrap();
        assert_eq!(bounded["assessment_id"], "keep");
        assert_eq!(bounded["suggestions"], json!([report["suggestions"][0]]));
        assert_eq!(bounded["omitted_suggestions"], 9);
        assert_eq!(bounded["report_budget_limited"], true);
        assert_eq!(bounded["suggestions_complete"], false);
        let tiny = ExecutionLimits {
            record_bytes: 12,
            ..limits
        };
        assert!(fit_report(report, &tiny).is_err());
    }
}
