//! Check terminology independently of evidence and premise dependencies.
use super::{Checker, repr};
use std::collections::BTreeSet;

impl Checker<'_> {
    pub(super) fn definitions(&mut self) {
        let p = self.program;
        for value in p.definitions.values() {
            if value.statement.trim().is_empty() {
                self.error(
                    "empty_statement",
                    "A definition requires a statement",
                    Some(&value.name),
                );
            }
            self.definition_references(&value.name, &value.definitions);
        }
        for (owner, names) in p.definition_references() {
            self.definition_references(owner, names);
        }
        if self.references {
            self.definition_cycles();
        }
    }

    fn definition_references(&mut self, owner: &str, names: &[String]) {
        let mut seen = BTreeSet::new();
        for name in names {
            if !seen.insert(name) {
                self.error(
                    "duplicate_definition_reference",
                    format!("Definition {} occurs more than once", repr(name)),
                    Some(owner),
                );
            } else {
                self.reference(
                    name,
                    self.program.definitions.contains_key(name),
                    "definition",
                    owner,
                );
            }
        }
    }

    // Follow only resolved edges. Each active definition holds one iterator,
    // so stack size is bounded by the checked declaration count.
    fn definition_cycles(&mut self) {
        let definitions = &self.program.definitions;
        let mut active = BTreeSet::new();
        let mut complete = BTreeSet::new();
        for (root, definition) in definitions {
            if complete.contains(root) {
                continue;
            }
            active.insert(root);
            let mut stack = vec![(root, definition.definitions.iter())];
            while let Some((owner, children)) = stack.last_mut() {
                let Some(name) = children.next() else {
                    active.remove(*owner);
                    complete.insert(*owner);
                    stack.pop();
                    continue;
                };
                let Some(next) = definitions.get(name) else {
                    continue;
                };
                if complete.contains(name) {
                    continue;
                }
                if !active.insert(name) {
                    self.error(
                        "definition_cycle",
                        format!("Reference to {} creates a definition cycle", repr(name)),
                        Some(owner),
                    );
                    return;
                }
                stack.push((name, next.definitions.iter()));
            }
        }
    }
}
