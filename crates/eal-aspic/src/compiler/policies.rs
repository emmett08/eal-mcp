use super::translation::Translation;
use super::*;

/// Resolve a checked priority declaration to a symbol present in this theory.
fn priority_symbol<'a>(mapping: &'a Value, name: &str) -> Result<Option<&'a str>, AspicError> {
    let (entry, symbol, admitted) = if let Some(entry) = mapping["evidence"].get(name) {
        (entry, "atom", "available")
    } else {
        let entry = mapping["arguments"]
            .get(name)
            .or_else(|| mapping["assumptions"].get(name))
            .ok_or("Missing priority declaration")?;
        (entry, "rule_id", "emitted")
    };
    let id = entry[symbol].as_str().ok_or("Missing priority symbol")?;
    Ok((entry[admitted] == true).then_some(id))
}

impl Translation<'_> {
    pub(super) fn finish(
        mut self,
        options: &CompileOptions<'_>,
    ) -> Result<(Value, Value), AspicError> {
        let program = self.program;
        let claims = &self.claims;
        let evidence = &self.evidence;
        let annotations = &self.annotations;
        let directive = |item: &s::ArgumentationDirective| annotations.directive(item);
        let mapping = &mut self.mapping;
        let premises = &mut self.premises;
        let contraries = &mut self.contraries;
        let structural = &self.structural;
        let basis_needed = &mut self.basis_needed;
        for item in &program.argumentation_directives {
            if item.kind == "contrary" {
                let other = item
                    .other
                    .as_deref()
                    .ok_or("Contrary directive has no target")?;
                let pair = json!({"attacker":claims[item.name.as_str()],"target":claims[other]});
                contraries.push(pair.clone());
                let mut origin = pair;
                origin["target_kind"] = json!("claim");
                origin["attacker_name"] = json!(item.name);
                origin["target_name"] = json!(other);
                origin["annotation"] = directive(item)?;
                mapping["contraries"].as_array_mut().unwrap().push(origin);
            }
        }
        if *basis_needed || premises.is_empty() {
            premises.push(json!({"atom":structural,"kind":"axiom"}));
            mapping["structural_basis"] = json!({"atom":structural,"meaning":"Structural carrier for a zero-antecedent rule or empty snapshot; no observation"});
        }
        let mut theory = json!({"premises":self.premises,"rules":self.rules,"contraries":self.contraries,"goal":claims[options.goal]});
        let preferences: Vec<_> = program
            .argumentation_directives
            .iter()
            .filter(|d| d.kind == "prefer")
            .collect();
        let selected_preference =
            options
                .preference
                .filter(|p| !p.is_empty())
                .unwrap_or(if preferences.is_empty() {
                    "minimum_rank"
                } else {
                    "last_link_partial"
                });
        if !preferences.is_empty() && selected_preference != "last_link_partial" {
            return Err("Reviewed priorities require last_link_partial preference".into());
        }
        if options.semantics != "grounded"
            || options.query_mode != "sceptical"
            || selected_preference != "minimum_rank"
        {
            theory["options"] = json!({"semantics":options.semantics,"query_mode":options.query_mode,"preference":selected_preference});
        }
        // Only emitted endpoints enter the solver's transitive order. Retain
        // the excluded declarations by source name so a reviewer can trace
        // a lost path back to the evidence or rule that disappeared.
        let mut inactive = Vec::new();
        if !preferences.is_empty() {
            let mut priorities = Vec::new();
            for item in preferences {
                let other = item
                    .other
                    .as_deref()
                    .ok_or("Priority directive has no target")?;
                let kind = if evidence.contains_key(item.name.as_str()) {
                    "premise"
                } else {
                    "rule"
                };
                let higher = priority_symbol(mapping, &item.name)?;
                let lower = priority_symbol(mapping, other)?;
                if let (Some(higher), Some(lower)) = (higher, lower) {
                    priorities.push(json!({"kind":kind,"higher":higher,"lower":lower}));
                } else {
                    let mut missing = Vec::new();
                    if higher.is_none() {
                        missing.push(item.name.as_str());
                    }
                    if lower.is_none() {
                        missing.push(other);
                    }
                    inactive.push(json!({
                        "kind":kind,"higher":item.name,"lower":other,"missing":missing
                    }));
                }
            }
            theory["priorities"] = Value::Array(priorities);
        }
        mapping["inactive_priorities"] = Value::Array(inactive);
        for table in [
            "claims",
            "evidence",
            "assumptions",
            "arguments",
            "objections",
        ] {
            for (name, entry) in mapping[table].as_object_mut().unwrap() {
                if let Some(source) = program.source_files.get(name) {
                    entry["source_file"] = json!(source);
                }
                if table == "arguments" {
                    let argument = &program.arguments[name];
                    if let Some(transfer) = &program.reasoning[&argument.reasoning].transfer {
                        entry["scope_transfer"] =
                            serde_json::to_value(transfer).map_err(|error| error.to_string())?;
                    }
                }
            }
        }

        Ok((theory, self.mapping))
    }
}
