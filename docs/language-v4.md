# Express the evidence dependency in EAL/4

An EAL source connects a claim to observations, inference rules, assumptions and
objections. The executable part of that source determines which observations
must be acquired before a dependent calculation or claim can be assessed. Start
with the [complete example](getting-started.md) if you have not yet run a package.

`language "EAL/4"` fixes these semantics for the root and every imported module.
A declaration has the same method-input meaning when compiled alone or imported,
and imported identifiers resolve lexically. Older roots and modules are rejected
before acquisition. Migrate the whole import closure together.

Typed observation envelopes retain explicit identity, unit and scope checks.
Acquired empirical fields can merge with authored query fields only when overlaps
agree. That rule prevents a tool result from silently changing the fixed query
whose result the argument interprets.

## Named definitions

A `definition` gives a term or symbol a meaning within its scope. The optional
`definitions` field identifies the terms used by a claim, assumption, reasoning
declaration or another definition. Existing EAL/4 programmes need no changes.

```eal
language "EAL/4"
definition Domain {
  statement "Z is the set of observations for which a decision is required."
}
definition DecisionRule {
  statement "A deterministic decision rule assigns exactly one action to each element of Z."
  definitions [Domain]
}
environment binary {
  require domain == "binary"
}
claim incomplete {
  environment binary
  definitions [DecisionRule]
  statement "For Z = {0, 1}, the assignment δ(1) = b alone leaves the decision rule incomplete."
}
```

Each definition has one non-blank `statement`. A declaration may cite one
non-empty list of distinct definition names. A reference resolves in the
nearest enclosing namespace that declares the name. The search stops at the
root of an imported file or a pattern instance. For example, after
`import "terms.eal" as terms`, `definitions [terms.DecisionRule]` cites the
imported declaration. Its reference to `Domain` resolves to `terms.Domain`
even if the importing file also declares `Domain`. Validation
rejects unresolved names, references to other kinds of declaration and cycles
between definitions.

The claim remains unsupported until an argument establishes it. EAL checks
the names in each list and treats the statements as prose. Definitions cannot
supply evidence, premises or backing. A challenge to the applicability of a
definition can target a separate claim about its use in the model.

The compiled programme retains each declaration's direct references.
Assessments and compiled ASPIC source maps retain the `definitions` table
and, when present, the `definition_references` from claims, assumptions and
reasoning declarations. The table includes links between definitions.
Changing a definition changes the programme digest. Definitions introduce
no ASPIC premises or rules.

## Evidence inputs and dependencies

An evidence declaration selects exactly one external `tool` or a pure `derive`
expression. Its `kind`, `environment`, `max_age` and at least one `require`
predicate remain mandatory. An explicit derivation replaces an inherited context
tool. An explicit tool and derivation in one declaration are rejected.

```eal
language "EAL/4"
environment demonstration {
  require snapshot == "finite-v1"
}
tool snapshot_reader {
  version "1"
}
evidence snapshot {
  tool snapshot_reader
  kind observation
  environment demonstration
  max_age 3600
  input {}
  require complete == true
}
evidence count_check {
  derive object("count", count(items))
  kind calculation
  environment demonstration
  max_age 3600
  input {"items": null}
  bind "/items" from snapshot "/items"
  require count == 3
}
```

Each `bind` copies a selected normalised observation value into an existing
location in the literal input. Both pointers use RFC 6901, including the empty
root pointer and `~0`/`~1` key escapes. The source pointer addresses observation
`value`, never executor metadata. Missing destinations, malformed pointers,
overlapping destinations, unknown evidence and cross-environment dependencies
are static errors. Missing source values are acquisition errors, not null values.
Schema information supplied by tools is checked at the execution boundary. The
language does not pretend an unconnected tool's output shape is statically known.

Bindings resolve lexically inside modules and expanded patterns. Collection
follows the transitive acquisition closure with each parent before its consumers.
The claim planner retains each dependency once and distinguishes external tool
calls from pure derivations in its estimate. Acquisition cycles are rejected.
Objection cycles retain their existing argumentation semantics.

An input binding supplies data. If the snapshot above contains three items
but declares `complete == false`, the count can pass while the completeness
test fails. An argument that there are exactly three items in the inventory
needs both `snapshot` and `count_check` as evidence. A failed source predicate
can leave its fields usable for a narrower conclusion about the supplied list.

## Pure derivation contract

A derivation evaluates the closed EAL expression language against its resolved
input and must return a JSON object. `derive result` can select a constructed
input object. `object("count", count(items), "total", sum(values))` constructs
an object explicitly. Object keys are unique strings. Physical quantity values
cannot silently lose their unit metadata inside a JSON object. Scalar or unknown
results produce explicit diagnostics. There is no implicit result wrapper, shell
evaluation, network operation or general-purpose code execution in an expression.

The array functions `at(array,index)`, `flatten(array)`, `contains(array,value)`
and `distinct(array)` operate on bounded finite JSON. `at` uses a nonnegative
integer index and rejects missing entries. `flatten` removes one array level
and preserves other elements without coercion. Identity comparisons preserve JSON scalar types
and exact integers. These operations do not certify that the original source
population was complete or representative.

Ordinary integer addition, subtraction and multiplication preserve exact
integers. Fractional inputs and ordinary division use binary64 arithmetic.
Rounding can change a decision at an inclusive deadline or move an interval
endpoint inside its mathematical bound. Where equality matters, collect
integer ticks in a declared unit or encode the original decimal as an
`eal.exact-number/1` numerator and denominator for the
[exact arithmetic functions](executable-programs.md). Digits lost at
acquisition cannot be recovered by later conversion. For rates with
positive denominators, integer cross-products also give exact comparisons.

Pure derived records retain their dependencies and original measurement age.
A later calculation must not make old observations fresh. Source predicates,
method checks and interpretation assumptions remain separate obligations. A
calculation cannot confer external source authority on its output.

An assessment can check a retained reading against an earlier time. Its age
at that time says how recent the reading was. A claim about what an engineer
could use then also needs evidence of receipt by that engineer before the
decision. Check any calibration interval at the measurement time. The
[decision cutoff example](../examples/executable/decision-cutoff/) varies
each condition independently.

## Authored method inputs

For a typed conclusion in EAL/4, omitting `binding evidence_id` selects
the proposition's authored `query` as a complete method input. Static validation
checks it against the installed method's full input schema. This permits, for
example, a deductive query without requiring a collector to echo its fixed
formulae. Evidence, premises, applicability assumptions and objections still
control the argument's support.

A complete typed `finite_probability/1` query may establish a mathematical
consequence without support records. An empty-premise `deductive/1` query may
similarly establish a tautology when its proposition requires `entailed == true`.
These narrow exceptions create no observation or refreshed measurement time;
they do not verify prose interpretation or physical applicability. Other
arguments retain the evidence, assumption or premise requirement. See
[exact finite probability](finite-probability.md) for mappings and bounds.

An explicit method evidence binding supplies acquired empirical fields. The
runtime checks their correspondence with the authored query. A method result
records the evaluated input separately from observation identity. Authored
formulae and empirical observations never become interchangeable evidence.

## Identity, formatting and ownership

The compiler owns name resolution, static shape checks, dependency validation
and method-contract checks. Pure expression and method evaluators do not invoke
external tools. Runtime adapters own external transport and normalisation.

Authored formatting preserves the typed AST. Semantic formatting checks the
composed executable meaning after reparsing. `semantic_format::executable_digest`
hashes validated executable declarations, including bindings, derivations,
propositions and objections. It excludes source locations, import deployment
paths and retained authoring syntax. The source-byte digest remains separate:
semantic equality never rewrites historical source identity or observation age.

The implementation uses one compiler pipeline with independent recognition,
composition and static-validation stages. The bounded expression interpreter is
a pure strategy selected by the evidence declaration. External adapter selection
belongs to operator configuration. Adding another transport does not require
changing argument semantics, and adding another method does not require a new
collector protocol.


Continue with [executable programmes](executable-programs.md) to connect these
semantics to method inputs and reviews, or with [direct tools](direct-tools.md)
to bind an acquisition. Return to the [documentation path](index.md).
