//! Author-supplied classifications. Identifiers never select a role or a method.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt, str::FromStr};

// Use the same closed vocabulary for lowering, formatting, JSON and discovery.
macro_rules! vocabulary {
    ($name:ident, $description:literal, $($variant:ident => $word:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name {
            $(#[serde(rename = $word)] $variant),+
        }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $word),+
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl FromStr for $name {
            type Err = String;
            fn from_str(word: &str) -> Result<Self, Self::Err> {
                match word {
                    $($word => Ok(Self::$variant),)+
                    _ => Err(format!("Unknown {} {word:?}. Expected one of {}",
                        $description, [$($word),+].join(", "))),
                }
            }
        }
    };
}

vocabulary!(
    QualifierKind, "qualifier kind",
    Scope => "scope",
    Applicability => "applicability",
    Strength => "strength",
    Interpretation => "interpretation",
);

vocabulary!(
    ReasoningMode, "reasoning mode",
    Deductive => "deductive",
    Inductive => "inductive",
    Abductive => "abductive",
    Causal => "causal",
    Counterfactual => "counterfactual",
    Analogical => "analogical",
    Temporal => "temporal",
    Probabilistic => "probabilistic",
    Practical => "practical",
);

impl ReasoningMode {
    const METHODS: &'static [(&'static str, Self)] = &[
        ("deductive/1", Self::Deductive),
        ("inductive/1", Self::Inductive),
        ("abductive/1", Self::Abductive),
        ("causal/1", Self::Causal),
        ("counterfactual/1", Self::Counterfactual),
        ("analogical/1", Self::Analogical),
        ("temporal/1", Self::Temporal),
        ("finite_probability/1", Self::Probabilistic),
    ];

    /// Mode required if the author classifies this specialised step.
    /// Other methods impose no mode constraint. Never infer one from a prefix.
    pub fn for_method(method: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(id, mode)| (id == method).then_some(mode))
    }
}

vocabulary!(
    ObjectionRole, "objection role",
    Underminer => "underminer",
    Undercutter => "undercutter",
    Rebuttal => "rebuttal",
);

impl ObjectionRole {
    /// An undermined claim must additionally occur as a premise after expansion.
    pub const fn target_kinds(self) -> &'static [&'static str] {
        match self {
            Self::Underminer => &["assumption", "claim"],
            Self::Undercutter => &["reasoning", "argument"],
            Self::Rebuttal => &["claim"],
        }
    }
}

/// Common authoring constraints for CLI and MCP discovery. The method registry
/// remains a catalogue of executable contracts with its own fingerprint.
pub fn describe_annotations(registry: &crate::methods::MethodRegistry) -> Value {
    let constraints: BTreeMap<_, _> = ReasoningMode::METHODS
        .iter()
        .copied()
        .filter(|(method, _)| registry.get(method).is_some())
        .collect();
    let targets: BTreeMap<_, _> = ObjectionRole::ALL
        .iter()
        .map(|role| (role.as_str(), role.target_kinds()))
        .collect();
    json!({
        "reasoning_modes": {"values": ReasoningMode::ALL, "method_constraints": constraints},
        "qualifier_kinds": {"values": QualifierKind::ALL, "targets": ["claim", "reasoning", "argument"],
            "evidence": {"required": ["applicability"], "optional": ["scope"], "prohibited": ["strength", "interpretation"]}},
        "objection_roles": {"values": ObjectionRole::ALL, "target_kinds": targets},
    })
}
