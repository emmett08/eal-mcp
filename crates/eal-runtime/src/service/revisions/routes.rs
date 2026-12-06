//! Check positive paths to the requested claim. A usable value can flow through
//! `bind` after a measured negative. Reading that value does not require the
//! parent's predicate to pass. Nor does the presence of a possible objection.
use super::{Advice, Program};
use crate::requirements::Requirements;
use eal_core::semantic::Argument;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const DETAILS: usize = 16;

// Full condition IDs already occur in the report. Avoid copying arbitrarily
// large identifiers into every witness. Omit whole references and count them.
fn references<'a>(ids: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut bytes = 2048usize;
    ids.take(DETAILS)
        .take_while(|id| {
            if let Some(rest) = bytes.checked_sub(id.len()) {
                bytes = rest;
                true
            } else {
                false
            }
        })
        .collect()
}

pub(super) fn analyse(
    program: &Program,
    review: &Value,
    outcomes: &BTreeMap<&str, Requirements>,
    necessary_conditions: &[Vec<String>],
    out: &mut Advice,
) -> Result<BTreeSet<usize>, String> {
    let target = review["claim"].as_str().ok_or("Missing reviewed claim")?;
    let arguments: Vec<_> = program
        .arguments
        .values()
        .filter(|a| review["arguments"].get(&a.name).is_some())
        .collect();
    // Apply a single work allowance across all condition groups, repeated
    // witness traversals and comparisons. Report partial analysis explicitly.
    let mut budget = Budget(program.limits.composed_edges);
    // The comparison with the caller's expectation costs one pass over
    // the supplied IDs. Preserve it even if no witness fits the graph budget.
    let unmet: BTreeSet<_> = necessary_conditions
        .iter()
        .enumerate()
        .filter(|(_, group)| {
            !group
                .iter()
                .any(|id| outcomes[id.as_str()] == Requirements::Met)
        })
        .map(|(index, _)| index)
        .collect();
    let supported = review["assessment_complete"] == true && review["claim_status"] == "supported";
    let mut witnessed = BTreeSet::new();
    let mut reported = BTreeSet::new();
    // Spend the shared budget on actual discrepancies before possible ones.
    'search: for live in [true, false] {
        for (index, group) in necessary_conditions.iter().enumerate() {
            let met = !unmet.contains(&index);
            if live && (!supported || met) {
                continue;
            }
            let alternatives: Vec<_> = references(group.iter().map(String::as_str))
                .into_iter()
                .map(|id| json!({"id":id,"requirements":outcomes[id]}))
                .collect();
            let details = json!({
                "condition_index":index, "alternatives":alternatives,
                "alternatives_omitted":group.len()-alternatives.len(),
                "any_met":met, "target_status":review["claim_status"]
            });
            let guards = group.iter().map(String::as_str).collect();
            let Some(paths) = paths_without(
                program,
                &arguments,
                &guards,
                target,
                live.then_some(review),
                &mut budget,
            ) else {
                out.limit("The positive route search reached its work limit.");
                break 'search;
            };
            for root in &paths.roots {
                if !reported.insert((index, &root.name)) {
                    continue;
                }
                let Some(witness) = paths.witness(root, &mut budget) else {
                    out.limit("Tracing an alternative derivation reached the route work limit.");
                    break 'search;
                };
                let (priority, rule, basis, finding) = if live {
                    witnessed.insert(index);
                    (
                        0,
                        "required_condition_bypassed",
                        "observed",
                        "The assessment supports the claim through this route although none of the alternatives in the caller's necessary condition passed.",
                    )
                } else {
                    (
                        2,
                        "possible_condition_bypass",
                        "structural",
                        "This derivation has no explicit positive requirement for any alternative in the caller's condition. Other predicates, methods or objections may still prevent support when the condition fails.",
                    )
                };
                out.push_with(priority, || {
                    let mut facts = details.clone();
                    facts["argument_status"] = review["arguments"][&root.name]["status"].clone();
                    let shown = references(witness.iter().copied());
                    facts["witness_omitted"] = json!(witness.len() - shown.len());
                    facts["witness_arguments"] = json!(shown);
                    json!({
                    "rule":rule,"basis":basis,"target":{"kind":"argument","id":root.name},
                    "observed":facts,"finding":finding,
                    "action":"Follow the listed arguments as one example. Check other derivations of their premises too. If the condition is indispensable, narrow the claim, remove the unjustified route or require a passing alternative on each relevant path. Preserve independent justifications and review the stated condition.",
                    "verify":"Reassess with every alternative contradicted, then unavailable. Withhold the stronger conclusion in both cases if the condition is necessary. Repeat with each alternative satisfied in turn, keeping the other prerequisites in force where possible."
                    })
                });
            }
        }
    }
    if supported {
        for index in unmet.difference(&witnessed) {
            out.limit("An unmet condition conflicts with support but no complete witness was traced for it.");
            out.push_with(0, || json!({
                "rule":"support_without_required_result", "basis":"observed",
                "target":{"kind":"claim","id":target},
                "observed":{"condition_index":index,"any_met":false,"target_status":"supported"},
                "finding":"The claim has support although no alternative in this caller condition passed. The analysis did not establish which route accounts for the discrepancy.",
                "action":"Inspect the retained explanation and confirm whether the condition is necessary before revising any route.",
                "verify":"Test the proposed inference with contrary, unavailable and confirming observations."
            }));
        }
    }
    if compare_inputs(&arguments, review, out, &mut budget).is_none() {
        out.limit("Comparing the inputs of parallel arguments reached the route work limit.");
    }
    Ok(unmet)
}

struct Budget(usize);

impl Budget {
    fn spend(&mut self, n: usize) -> Option<()> {
        self.0 = self.0.checked_sub(n)?;
        Some(())
    }
}

struct Paths<'a> {
    roots: Vec<&'a Argument>,
    // One witness per premise suffices to demonstrate a route. Avoid expanding
    // all combinations of independent alternatives in a shared subgraph.
    by_claim: BTreeMap<&'a str, &'a Argument>,
}

impl<'a> Paths<'a> {
    fn witness(&self, root: &'a Argument, budget: &mut Budget) -> Option<Vec<&'a str>> {
        let mut queue = VecDeque::from([root]);
        let mut seen = BTreeSet::new();
        let mut names = Vec::new();
        while let Some(a) = queue.pop_front() {
            if seen.insert(&a.name) {
                budget.spend(1 + a.premises.len())?;
                names.push(a.name.as_str());
                queue.extend(a.premises.iter().map(|p| self.by_claim[p.as_str()]));
            }
        }
        Some(names)
    }
}

/// Remove applications requiring a member of the group. An argument survives
/// when every premise has some surviving derivation. For an observed finding
/// restrict the search to accepted applications in the retained assessment,
/// which already accounts for attacks and defences. A structural search makes
/// no assertion about the result of evaluating changed observations.
fn paths_without<'a>(
    program: &Program,
    arguments: &[&'a Argument],
    guards: &BTreeSet<&str>,
    target: &str,
    live: Option<&Value>,
    budget: &mut Budget,
) -> Option<Paths<'a>> {
    let mut waiting: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut remaining = vec![0; arguments.len()];
    let mut queue = VecDeque::new();
    for (i, a) in arguments.iter().enumerate() {
        budget.spend(1)?;
        if live.is_some_and(|r| r["arguments"][&a.name]["status"] != "supported") {
            continue;
        }
        let backing = &program.reasoning[&a.reasoning].backing;
        budget.spend(a.evidence.len() + a.assumptions.len() + backing.len() + a.premises.len())?;
        if a.evidence
            .iter()
            .chain(backing)
            .any(|id| guards.contains(id.as_str()))
            || a.assumptions
                .iter()
                .any(|id| guards.contains(program.assumptions[id].validation.as_str()))
        {
            continue;
        }
        remaining[i] = a.premises.len();
        if remaining[i] == 0 {
            queue.push_back(i);
        }
        for premise in &a.premises {
            waiting.entry(premise).or_default().push(i);
        }
    }
    let mut paths = Paths {
        roots: vec![],
        by_claim: BTreeMap::new(),
    };
    while let Some(i) = queue.pop_front() {
        let a = arguments[i];
        if a.conclusion == target {
            paths.roots.push(a);
        }
        if let std::collections::btree_map::Entry::Vacant(entry) =
            paths.by_claim.entry(&a.conclusion)
        {
            entry.insert(a);
            for &j in waiting.get(a.conclusion.as_str()).into_iter().flatten() {
                remaining[j] -= 1;
                if remaining[j] == 0 {
                    queue.push_back(j);
                }
            }
        }
    }
    Some(paths)
}

/// Without relying on the caller to name a requirement, ask about asymmetry
/// between applications of the very same warrant to the same conclusion.
/// Restrict this heuristic to strict subsets. Independent alternatives with
/// different inputs are common and need no blanket recommendation to merge.
fn compare_inputs(
    arguments: &[&Argument],
    review: &Value,
    out: &mut Advice,
    budget: &mut Budget,
) -> Option<()> {
    let mut groups = BTreeMap::new();
    for &a in arguments {
        budget.spend(1 + a.evidence.len() + a.assumptions.len() + a.premises.len())?;
        // Declaration identifiers are unique across kinds in a lowered program.
        let inputs: BTreeSet<_> = a
            .evidence
            .iter()
            .chain(&a.assumptions)
            .chain(&a.premises)
            .collect();
        groups
            .entry((&a.conclusion, &a.reasoning, &a.binding))
            .or_insert_with(Vec::new)
            .push((a, inputs));
    }
    for group in groups.values_mut() {
        // Equal-sized sets cannot be strict subsets. Skip the entire run
        // even when hundreds of alternatives share the same shape.
        group.sort_by_key(|(_, inputs)| inputs.len());
        for (short, inputs) in group.iter() {
            let first = group.partition_point(|(_, other)| other.len() <= inputs.len());
            for (other, more) in &group[first..] {
                budget.spend(1 + inputs.len())?;
                if !inputs.is_subset(more) {
                    continue;
                }
                budget.spend(more.len())?;
                let omitted = references(more.difference(inputs).map(|id| id.as_str()));
                out.push_with(3, || json!({
                    "rule":"compare_support_routes","basis":"question",
                    "target":{"kind":"argument","id":short.name},
                    "observed":{"claim":short.conclusion,"reasoning":short.reasoning,"stronger_argument":other.name,
                        "weaker_status":review["arguments"][&short.name]["status"],
                        "stronger_status":review["arguments"][&other.name]["status"],
                        "omitted_inputs":omitted,"omitted_input_count":more.len()-inputs.len()-omitted.len()},
                    "finding":"These arguments use the same reasoning for the same conclusion. This argument requires a strict subset of the direct inputs of the argument labelled stronger. Does the inference still hold without the additional checks?",
                    "action":"Inspect the rationale and indirect dependencies. Preserve independent support. If a missing check is essential, require it on this route too, remove the redundant route or narrow its conclusion.",
                    "verify":"Vary the additional inputs while keeping shared facts fixed where possible. Check whether the conclusion still follows when the additional inputs fail or are unavailable."
                }));
            }
        }
    }
    Some(())
}
