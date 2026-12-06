use super::*;
use crate::AspicError;

// Retain source diagnostic category labels without changing the native
// machine-readable Invalid/Incomplete distinction.
fn execution_error(error: AspicError) -> AspicError {
    match error {
        AspicError::Incomplete(message) => AspicError::Incomplete(format!(
            "Bounded ASPIC execution failed: BudgetExceeded: {message}"
        )),
        AspicError::Invalid(message) => AspicError::Invalid(format!(
            "Bounded ASPIC execution failed: Method execution failed: ValueError: {message}"
        )),
    }
}

/// Keep the explicit method and viewer schemas stable. The compiled report
/// supplies the inputs to a reciprocal comparison, even for a blocked attack.
/// Executions in a separate worker return the arguments in construction order.
fn preference_basis(formal: &Value) -> Result<Value, AspicError> {
    use crate::solver::LastLinks;

    let policy = &formal["preference"];
    let mut links = BTreeMap::new();
    if policy != "minimum_rank" {
        for argument in formal["arguments"]
            .as_array()
            .ok_or("Missing formal arguments")?
        {
            let id = argument["id"].as_str().ok_or("Missing argument ID")?;
            let (ordinary, defeasible) = match argument["top"].as_str() {
                Some("ordinary") => (argument["conclusion"].as_str(), None),
                Some("defeasible") => {
                    let rule = argument["rule_id"]
                        .as_str()
                        .ok_or("Missing defeasible rule ID")?;
                    (None, Some(rule))
                }
                _ => (None, None),
            };
            let children = argument["direct_subarguments"]
                .as_array()
                .ok_or("Missing direct subarguments")?
                .iter()
                .map(|child| {
                    child
                        .as_str()
                        .and_then(|key| links.get(key))
                        .ok_or("Expected an earlier direct subargument")
                })
                .collect::<Result<Vec<_>, _>>()?;
            let basis = LastLinks::collect(ordinary, defeasible, children);
            // Every reported element comes from this argument or one of
            // its subarguments. Bound expansion even for malformed worker data.
            let bound = argument["subarguments"]
                .as_array()
                .ok_or("Missing subarguments")?
                .len()
                + 1;
            if basis.last_rule_ids.len() + basis.ordinary_atoms.len() > bound {
                return Err("Last links exceed the reported argument structure".into());
            }
            if links.insert(id, basis).is_some() {
                return Err("Repeated formal argument ID".into());
            }
        }
    }
    Ok(json!({
        "policy": policy,
        "uses_numeric_ranks": policy != "last_link_partial",
        "last_links": links
    }))
}

/// Immutable, checked observation snapshot. Detached JSON getters cannot alter
/// the private provenance proof. There is no unchecked public constructor or
/// deserializer for independently supplied formal theories and source maps.
#[derive(Clone, Debug)]
pub struct CompiledTheory {
    theory: Value,
    source_map: Value,
    assessment: Value,
    limits: ExecutionLimits,
    integrity: [String; 3],
}
impl CompiledTheory {
    pub(super) fn new(
        theory: Value,
        source_map: Value,
        assessment: Value,
        limits: ExecutionLimits,
    ) -> Result<Self, AspicError> {
        let integrity = [
            canonical::canonical_digest(&theory, &limits)?,
            canonical::canonical_digest(&source_map, &limits)?,
            canonical::canonical_digest(&assessment, &limits)?,
        ];
        let snapshot = Self {
            theory,
            source_map,
            assessment,
            limits,
            integrity,
        };
        snapshot.checked()?;
        Ok(snapshot)
    }
    fn checked(&self) -> Result<(), AspicError> {
        let check = || -> Result<(), String> {
            self.limits.validate()?;
            let digests = [
                canonical::canonical_digest(&self.theory, &self.limits)?,
                canonical::canonical_digest(&self.source_map, &self.limits)?,
                canonical::canonical_digest(&self.assessment, &self.limits)?,
            ];
            if digests != self.integrity {
                return Err("compiled theory, assessment or source map was modified".into());
            }
            let mapping = &self.source_map;
            let goal = mapping["goal"]["claim"]
                .as_str()
                .ok_or("Invalid compiled goal claim")?;
            if mapping["profile"] != PROFILE
                || mapping["theory_digest"] != digests[0]
                || mapping["assessment_digest"] != digests[2]
                || mapping["snapshot_digest"] != snapshot_digest(mapping, &self.limits)?
                || mapping["backend"] != backend(&self.limits)?
                || mapping["execution_limits"] != self.limits.describe()
                || mapping["goal"]["atom"] != self.theory["goal"]
                || mapping["claims"][goal]["atom"] != self.theory["goal"]
                || self.assessment["claims"].get(goal).is_none()
                || [
                    "source_digest",
                    "assessed_at",
                    "context_fingerprint",
                    "method_registry_fingerprint",
                ]
                .iter()
                .any(|key| mapping[*key] != self.assessment[*key])
            {
                return Err("compiled theory and provenance identities disagree".into());
            }
            Ok(())
        };
        check().map_err(|error| {
            AspicError::Invalid(format!("Compiled snapshot integrity check failed: {error}"))
        })
    }
    pub fn theory(&self) -> Result<Value, AspicError> {
        self.checked()?;
        Ok(self.theory.clone())
    }
    pub fn source_map(&self) -> Result<Value, AspicError> {
        self.checked()?;
        Ok(self.source_map.clone())
    }
    pub fn assessment(&self) -> Result<Value, AspicError> {
        self.checked()?;
        Ok(self.assessment.clone())
    }
    pub fn limits(&self) -> Result<ExecutionLimits, AspicError> {
        self.checked()?;
        Ok(self.limits.clone())
    }
    /// Solve under the same captured limits, retaining the independent authored assessment.
    pub fn solve(&self) -> Result<Value, AspicError> {
        self.checked()?;
        self.solve_checked()
    }
    pub fn solve_with_executor(
        &self,
        executor: &dyn Fn(&Value, &ExecutionLimits) -> Result<Value, AspicError>,
    ) -> Result<Value, AspicError> {
        self.checked()?;
        self.solve_checked_with_executor(executor)
    }
    fn solve_checked(&self) -> Result<Value, AspicError> {
        self.solve_checked_with_executor(&crate::solver::solve_aspic)
    }
    fn solve_checked_with_executor(
        &self,
        executor: &dyn Fn(&Value, &ExecutionLimits) -> Result<Value, AspicError>,
    ) -> Result<Value, AspicError> {
        let contract = crate::registry::aspic_contract();
        let payload = json!({"theory":self.theory});
        if canonical::canonical_json_bytes(&payload, &self.limits)?.len() > contract.max_input_bytes
        {
            return Err(AspicError::Invalid(
                "Bounded ASPIC execution failed: Method input exceeds byte limit".into(),
            ));
        }
        let errors =
            methods::schema_errors_with_limits(&payload, &contract.input_schema, "$", &self.limits);
        if !errors.is_empty() {
            return Err(AspicError::Invalid(format!(
                "Bounded ASPIC execution failed: {}",
                errors.join("; ")
            )));
        }
        let formal = executor(&payload, &self.limits).map_err(execution_error)?;
        crate::registry::check_output_bytes(&formal, &self.limits).map_err(execution_error)?;
        let errors =
            methods::schema_errors_with_limits(&formal, &contract.output_schema, "$", &self.limits);
        if !errors.is_empty() {
            return Err(AspicError::Invalid(format!(
                "Bounded ASPIC execution failed: Method output contract violation: {}",
                errors.join("; ")
            )));
        }
        let mut by_rule: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
        for argument in formal["arguments"]
            .as_array()
            .ok_or_else(|| AspicError::Invalid("ASPIC result has no arguments".into()))?
        {
            if let Some(rule) = argument["rule_id"].as_str() {
                by_rule.entry(rule).or_default().push(argument);
            }
        }
        let mut routes = json!({});
        for (name, origin) in self.source_map["arguments"]
            .as_object()
            .ok_or_else(|| AspicError::Invalid("Compiled source map has no arguments".into()))?
        {
            let rule = origin["rule_id"].as_str().ok_or_else(|| {
                AspicError::Invalid("Compiled argument has no rule identity".into())
            })?;
            let arguments = by_rule.remove(rule).unwrap_or_default();
            let labels: Vec<_> = arguments.iter().map(|a| &a["label"]).collect();
            let ids: Vec<_> = arguments.iter().map(|a| &a["id"]).collect();
            let status = if arguments.iter().any(|a| a["label"] == "in") {
                "accepted"
            } else if arguments.iter().any(|a| a["label"] == "undecided") {
                "undecided"
            } else if labels.is_empty() {
                "unconstructed"
            } else {
                "rejected"
            };
            routes[name] = json!({
                "label_semantics": "grounded",
                "argument_ids": ids,
                "labels": labels,
                "status": status,
                "rule_id": rule,
                "emitted": origin["emitted"]
            });
        }
        let claim = self.source_map["goal"]["claim"]
            .as_str()
            .ok_or_else(|| AspicError::Invalid("Compiled goal has no claim identity".into()))?;
        let claim_status = if self.assessment["claims"][claim]["status"] == "out_of_scope" {
            "out_of_scope"
        } else {
            match formal["query_status"].as_str() {
                Some("accepted") => "supported",
                Some("rejected" | "undecided") => "contested",
                _ => "unsupported",
            }
        };
        Ok(json!({
            "profile": PROFILE,
            "formal": formal,
            "preference_basis": preference_basis(&formal)?,
            "routes": routes,
            "claim": claim,
            "claim_status": claim_status,
            "source_map": self.source_map
        }))
    }
    pub fn to_dict(&self) -> Result<Value, AspicError> {
        self.to_dict_with_executor(&crate::solver::solve_aspic)
    }
    pub fn to_dict_with_executor(
        &self,
        executor: &dyn Fn(&Value, &ExecutionLimits) -> Result<Value, AspicError>,
    ) -> Result<Value, AspicError> {
        self.checked()?;
        let mut projected = self.solve_checked_with_executor(executor)?;
        let claim = projected["claim"]
            .as_str()
            .ok_or_else(|| AspicError::Invalid("Compiled result has no goal".into()))?;
        let authored = self.assessment["claims"][claim]["status"].clone();
        projected["authored_claim_status"] = authored;
        projected["theory"] = self.theory.clone();
        projected["diagnostics"] = json!([]);
        projected["source_digest"] = self.source_map["source_digest"].clone();
        projected["snapshot_digest"] = self.source_map["snapshot_digest"].clone();
        Ok(projected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn snapshot() -> CompiledTheory {
        let context = json!({});
        compile_eal_aspic("language \"EAL/4\"\nenvironment lab {\nrequire true\n}\nclaim goal {\nstatement \"A bounded claim.\"\nenvironment lab\n}\n",&json!({}),CompileOptions::new("goal","2026-09-23T12:00:00Z",&context)).unwrap()
    }
    #[test]
    fn private_snapshot_mutations_and_reconstructed_forgeries_fail_integrity() {
        for part in 0..3 {
            let mut changed = snapshot();
            match part {
                0 => changed.theory["goal"] = json!("unrelated"),
                1 => changed.source_map["claims"]["goal"]["statement"] = json!("Changed meaning"),
                _ => changed.assessment["claims"]["goal"]["status"] = json!("out_of_scope"),
            }
            assert!(
                changed
                    .solve()
                    .unwrap_err()
                    .to_string()
                    .contains("snapshot integrity check failed")
            );
            assert!(changed.to_dict().is_err());
            assert!(changed.theory().is_err());
            assert!(changed.source_map().is_err());
            assert!(changed.assessment().is_err());
            assert!(changed.limits().is_err());
        }
        let original = snapshot();
        let mut mapping = original.source_map.clone();
        mapping["goal"]["claim"] = json!("another");
        mapping["snapshot_digest"] = json!(snapshot_digest(&mapping, &original.limits).unwrap());
        assert!(
            CompiledTheory::new(
                original.theory,
                mapping,
                original.assessment,
                original.limits
            )
            .unwrap_err()
            .to_string()
            .contains("provenance identities disagree")
        );
    }
}
