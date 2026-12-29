//! Packet sections and per-claim observation links follow the same dependencies.
//! In particular a claim can have objections even when it has no argument.
use super::shape::{identifier, ids, record_identifier};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

type Entries = Map<String, Value>;
type Index<'a> = BTreeMap<&'a str, Vec<String>>;

pub(super) struct Graph<'a> {
    claims: &'a Entries,
    arguments: &'a Entries,
    assumptions: &'a Entries,
    objections: &'a Entries,
    reasoning: &'a Entries,
    by_conclusion: Index<'a>,
    by_target: BTreeMap<&'a str, Index<'a>>,
}

#[derive(Default)]
pub(super) struct Dependencies {
    pub premises: BTreeSet<String>,
    pub arguments: BTreeSet<String>,
    pub assumptions: BTreeSet<String>,
    pub objections: BTreeSet<String>,
    pub evidence: BTreeSet<String>,
    pub skipped_arguments: usize,
    observation_limit: bool,
}

#[derive(Clone, Copy)]
enum View {
    Packet,
    Observations,
}

impl<'a> Graph<'a> {
    pub(super) fn new(
        claims: &'a Entries,
        arguments: &'a Entries,
        assumptions: &'a Entries,
        objections: &'a Entries,
        reasoning: &'a Entries,
    ) -> Result<Self, String> {
        let mut by_conclusion = Index::new();
        for (id, item) in arguments {
            if let Some(conclusion) = item.get("conclusion").and_then(Value::as_str) {
                by_conclusion
                    .entry(conclusion)
                    .or_default()
                    .push(identifier(&json!(id))?);
            }
        }
        for routes in by_conclusion.values_mut() {
            routes.sort();
        }
        let mut by_target = BTreeMap::<&str, Index<'a>>::new();
        for (id, item) in objections {
            if let (Some(kind), Some(target)) = (
                item.get("target_kind").and_then(Value::as_str),
                item.get("target").and_then(Value::as_str),
            ) {
                by_target
                    .entry(kind)
                    .or_default()
                    .entry(target)
                    .or_default()
                    .push(identifier(&json!(id))?);
            }
        }
        Ok(Self {
            claims,
            arguments,
            assumptions,
            objections,
            reasoning,
            by_conclusion,
            by_target,
        })
    }

    pub(super) fn routes(&self, claim: &str) -> &[String] {
        self.by_conclusion.get(claim).map_or(&[], Vec::as_slice)
    }

    pub(super) fn dependencies(&self, selected: &[String]) -> Result<Dependencies, String> {
        self.walk(selected, View::Packet)
    }

    pub(super) fn claim_observations(
        &self,
        claim: &str,
        evidence: &Entries,
    ) -> Result<(Vec<Value>, bool), String> {
        let reached = self.walk(&[claim.to_owned()], View::Observations)?;
        let references = reached
            .evidence
            .into_iter()
            .filter_map(|id| {
                let item = evidence.get(&id)?.as_object()?;
                let observation = item.get("run_id").and_then(record_identifier);
                Some(json!({"evidence_id": id, "observation_id": observation}))
            })
            .collect();
        Ok((references, reached.observation_limit))
    }

    fn walk(&self, roots: &[String], view: View) -> Result<Dependencies, String> {
        let mut reached = Dependencies::default();
        let mut pending = VecDeque::from_iter(roots.iter().cloned().map(Node::Claim));
        let mut visited = BTreeSet::new();
        while let Some(node) = pending.pop_front() {
            if !visited.insert(node.clone()) {
                continue;
            }
            if matches!(view, View::Observations) && visited.len() > 256 {
                reached.observation_limit = true;
                break;
            }

            // Look up objections by their declared target, including replies to
            // an objection and challenges to claims with no supporting route.
            let (kind, name) = node.target();
            match &node {
                Node::Claim(id) => {
                    pending.extend(self.routes(id).iter().cloned().map(Node::Argument));
                    if let Some(claim) = self.claims.get(id) {
                        for key in ["objections", "undecided_objections"] {
                            pending.extend(
                                ids(claim.get(key), false)?.into_iter().map(Node::Objection),
                            );
                        }
                    }
                }
                Node::Argument(id) => {
                    reached.arguments.insert(id.clone());
                    if matches!(view, View::Packet) && reached.arguments.len() > 128 {
                        reached.skipped_arguments += 1;
                        continue;
                    }
                    let entry = &self.arguments[id];
                    pending.extend(
                        ids(entry.get("attackers"), true)?
                            .into_iter()
                            .map(Node::Objection),
                    );
                    if let Some(deps) = entry.get("dependencies") {
                        reached.follow_support(deps, &mut pending)?;
                        reached
                            .evidence
                            .extend(ids(deps.get("qualifier_evidence"), false)?);
                        pending.extend(
                            ids(deps.get("assumptions"), false)?
                                .into_iter()
                                .map(Node::Assumption),
                        );
                        if let Some(rule) = deps.get("reasoning").filter(|v| v.is_string()) {
                            pending.push_back(Node::Reasoning(identifier(rule)?));
                        }
                    }
                }
                Node::Objection(id) => {
                    reached.objections.insert(id.clone());
                    // At most 128 objections fit. Any skipped here also count
                    // towards omitted.objections at the section limit.
                    if matches!(view, View::Packet) && reached.objections.len() > 128 {
                        continue;
                    }
                    if let Some(item) = self.objections.get(id) {
                        pending.extend(
                            ids(item.get("attackers"), true)?
                                .into_iter()
                                .map(Node::Objection),
                        );
                        reached.follow_support(item, &mut pending)?;
                    }
                }
                Node::Assumption(id) => {
                    reached.assumptions.insert(id.clone());
                    if let Some(item) = self.assumptions.get(id) {
                        if let Some(validation) = item.get("validation").filter(|v| v.is_string()) {
                            reached.evidence.insert(identifier(validation)?);
                        }
                        if let Some(statuses) = item.get("objection_statuses") {
                            for id in statuses
                                .as_object()
                                .ok_or("Assumption objection statuses must be a mapping")?
                                .keys()
                            {
                                pending.push_back(Node::Objection(identifier(&json!(id))?));
                            }
                        }
                    }
                }
                Node::Reasoning(id) => {
                    if let Some(item) = self.reasoning.get(id) {
                        reached.evidence.extend(ids(item.get("backing"), false)?);
                    }
                }
            }
            if let Some(targets) = self.by_target.get(kind).and_then(|group| group.get(name)) {
                pending.extend(targets.iter().cloned().map(Node::Objection));
            }
        }
        Ok(reached)
    }
}

impl Dependencies {
    fn follow_support(&mut self, deps: &Value, pending: &mut VecDeque<Node>) -> Result<(), String> {
        self.evidence.extend(ids(deps.get("evidence"), false)?);
        for premise in ids(deps.get("premises"), false)? {
            if self.premises.insert(premise.clone()) {
                pending.push_back(Node::Claim(premise));
            }
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Claim(String),
    Argument(String),
    Objection(String),
    Assumption(String),
    Reasoning(String),
}

impl Node {
    fn target(&self) -> (&'static str, &str) {
        match self {
            Self::Claim(id) => ("claim", id),
            Self::Argument(id) => ("argument", id),
            Self::Objection(id) => ("objection", id),
            Self::Assumption(id) => ("assumption", id),
            Self::Reasoning(id) => ("reasoning", id),
        }
    }
}
