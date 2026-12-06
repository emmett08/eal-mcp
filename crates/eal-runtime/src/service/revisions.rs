//! Read-only, claim-specific advice about the inference in a retained assessment.
//! No suggestion is evidence, a changed assessment or authority to finish.
use super::{Program, ReasoningService, Value, json};
use crate::requirements::Requirements;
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
        routes::analyse(&program, &report, &outcomes, &conditions, &mut advice)?;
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
        eal_core::canonical::canonical_json_bytes(&result, &self.limits)?;
        Ok(result)
    }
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
        self.items.insert((priority, self.total), item);
        self.total += 1;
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
