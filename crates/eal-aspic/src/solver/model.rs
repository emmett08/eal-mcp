//! Checked, finite theory data and constructed argument identities.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub(super) struct Theory {
    pub premises: Vec<Premise>,
    pub rules: Vec<Rule>,
    pub contraries: Vec<Contrary>,
    pub goal: String,
    #[serde(default)]
    pub options: Options,
    #[serde(default)]
    pub priorities: Vec<Priority>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Premise {
    pub atom: String,
    pub kind: String,
    pub rank: Option<u16>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Rule {
    pub id: String,
    pub kind: String,
    pub antecedents: Vec<String>,
    pub consequent: String,
    pub name: Option<String>,
    pub rank: Option<u16>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Contrary {
    pub attacker: String,
    pub target: String,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct Options {
    pub semantics: Option<String>,
    pub query_mode: Option<String>,
    pub preference: Option<String>,
}

impl Options {
    pub fn semantics(&self) -> &str {
        self.semantics.as_deref().unwrap_or("grounded")
    }
    pub fn query_mode(&self) -> &str {
        self.query_mode.as_deref().unwrap_or("sceptical")
    }
    pub fn preference(&self) -> &str {
        self.preference.as_deref().unwrap_or("minimum_rank")
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct Priority {
    pub kind: String,
    pub higher: String,
    pub lower: String,
}

pub(super) type Contraries = BTreeSet<(String, String)>;
pub(super) type Priorities = BTreeSet<(String, String, String)>;
pub(super) type Edges = BTreeSet<(usize, usize)>;

pub(super) struct CheckedTheory {
    pub theory: Theory,
    pub contraries: Contraries,
    pub atom_order: Option<Vec<String>>,
    pub priorities: Priorities,
}

#[derive(Clone, Debug)]
pub(super) struct Argument {
    pub conclusion: String,
    pub top: String,
    pub subarguments: Vec<usize>,
    pub direct_subarguments: Vec<usize>,
    pub strength: u16,
    pub rule_id: Option<String>,
    pub rule_name: Option<String>,
    pub rank: Option<u16>,
    pub links: LastLinks,
}

/// The last defeasible step on each branch supplies the comparison rules.
/// Ordinary premises can affect a last-link comparison only when neither
/// argument has such a rule. Use the same construction in the compiler report.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct LastLinks {
    pub last_rule_ids: BTreeSet<String>,
    pub ordinary_atoms: BTreeSet<String>,
}

impl LastLinks {
    pub(crate) fn collect<'a>(
        ordinary: Option<&str>,
        defeasible: Option<&str>,
        children: impl IntoIterator<Item = &'a Self>,
    ) -> Self {
        let mut links = Self::default();
        if let Some(rule) = defeasible {
            links.last_rule_ids.insert(rule.to_owned());
            return links;
        }
        if let Some(atom) = ordinary {
            links.ordinary_atoms.insert(atom.to_owned());
        }
        for child in children {
            links
                .last_rule_ids
                .extend(child.last_rule_ids.iter().cloned());
            links
                .ordinary_atoms
                .extend(child.ordinary_atoms.iter().cloned());
        }
        if !links.last_rule_ids.is_empty() {
            links.ordinary_atoms.clear();
        }
        links
    }
}

pub(super) struct Arguments {
    pub values: Vec<Argument>,
    pub by_atom: BTreeMap<String, Vec<usize>>,
}

pub(super) fn argument_id(index: usize) -> String {
    format!("A{index}")
}
