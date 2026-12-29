//! Check the declared limit separately from the evidence for applying it.
use super::{BTreeSet, Checker};
use crate::QualifierKind;

impl Checker<'_> {
    pub(super) fn qualifiers(&mut self) {
        let p = self.program;
        if p.qualifiers.is_empty() {
            return;
        }
        for q in p.qualifiers.values() {
            let exists = match q.target_kind.as_str() {
                "claim" => p.claims.contains_key(&q.target),
                "argument" => p.arguments.contains_key(&q.target),
                "reasoning" => p.reasoning.contains_key(&q.target),
                _ => {
                    self.error(
                        "invalid_qualifier_target",
                        "Expected claim, argument or reasoning",
                        Some(&q.name),
                    );
                    continue;
                }
            };
            self.reference(&q.target, exists, &q.target_kind, &q.name);
            if q.statement.trim().is_empty() {
                self.error(
                    "empty_statement",
                    "A qualifier requires a statement",
                    Some(&q.name),
                );
            }
            match q.category {
                QualifierKind::Applicability if q.evidence.is_empty() => self.error(
                    "missing_qualifier_evidence",
                    "Applicability requires evidence",
                    Some(&q.name),
                ),
                QualifierKind::Strength | QualifierKind::Interpretation
                    if !q.evidence.is_empty() =>
                {
                    self.error(
                        "unexpected_qualifier_evidence",
                        "Use a scope or applicability qualifier to require evidence",
                        Some(&q.name),
                    )
                }
                _ => {}
            }
            let mut seen = BTreeSet::new();
            for id in &q.evidence {
                self.reference(id, p.evidence.contains_key(id), "evidence", &q.name);
                if !seen.insert(id) {
                    self.error(
                        "duplicate_qualifier_evidence",
                        "Repeated qualifier condition",
                        Some(&q.name),
                    );
                }
            }
        }
        // Guard fan-out is bounded even when one rule applies to many routes.
        let mut remaining = p.limits.expanded_references;
        for route in p.arguments.values() {
            let Some(claim) = p.claims.get(&route.conclusion) else {
                continue;
            };
            for q in p.qualifiers_for(route) {
                let Some(left) = remaining.checked_sub(1 + q.evidence.len()) else {
                    self.error(
                        "resource_limit",
                        "Qualifier application budget exceeded",
                        Some(&q.name),
                    );
                    return;
                };
                remaining = left;
                for id in &q.evidence {
                    if let Some(e) = p.evidence.get(id) {
                        self.scope(&e.environment, &claim.environment, &q.name, id);
                    }
                }
            }
        }
    }
}
