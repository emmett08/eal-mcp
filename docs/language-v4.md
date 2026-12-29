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

## Reasoning modes and objection roles

An optional annotation follows the declaration name. Keep an imported anchor
such as `W124` stable when correcting the classification. EAL reads the
annotation independently of the name. Existing sources can omit both kinds
of annotation. An omitted value stays unspecified.

The [gauge example](../examples/objection-roles.eal) uses three challenges
to a claim that a part measures at least 10 mm. The gauge indicates 12 mm.
Its stated error bound is 2 mm. A certificate withdrawal challenges the
assumption, a fixture offset challenges the use of the gauge bound for the
whole measurement, and a reference reading of 9 mm challenges the conclusion.

```eal
reasoning W124 : deductive {
  method "structured/1"
  rationale "If the gauge bound covers the whole measurement, 12 mm indicated less at most 2 mm of positive error gives a lower bound of 10 mm."
  backing [B127]
}
objection UM1 : underminer = [evidence G2] -x> assumption A1
objection UC1 : undercutter = [evidence G3] -x> reasoning W124
objection R1 : rebuttal = [evidence G4] -x> claim C1
```

### Which inference does the warrant express?

Choose a primary mode for each warrant. The versioned `method` still selects
the evaluator and defines its inputs, output and limits. A specialised method
in the table accepts the corresponding mode or an omitted annotation.

| Authored mode | Specialised method | Bounded question |
| --- | --- | --- |
| `deductive` | `deductive/1` | Do the supplied propositional premises entail the conclusion? |
| `inductive` | `inductive/1` | What Wilson interval follows from the sample? |
| `abductive` | `abductive/1` | Which supplied hypothesis ranks highest under the given priors and likelihoods? |
| `causal` | `causal/1` | What difference in means follows under the declared study design? |
| `counterfactual` | `counterfactual/1` | How does an intervention change the model outcome with the same exogenous inputs? |
| `analogical` | `analogical/1` | How closely do the selected features correspond? |
| `temporal` | `temporal/1` | Does the sampled trace meet the stated property and coverage conditions? |
| `probabilistic` | `finite_probability/1` | What conditional probability follows from the finite model? |
| `practical` | No dedicated evaluator | Which action meets the stated constraints and objective, given the reviewed grounds? |

`structured/1` accepts every mode. It checks the declared support relation.
In the gauge example, a reviewer must still check the subtraction and whether
the gauge bound applies. A `deductive` label supplies no proof and a
`counterfactual` label supplies no intervention model. Methods outside the
table, including `grounded/1`, retain their own contracts and impose no
additional mode constraint.

Give distinct inferences separate warrants and connect them with premise
claims. For instance, one warrant may compute a probability, another may
deduce a bound and a third may recommend an action. Mathematical induction
is a deductive technique. An inductive generalisation from a sample has
different evidential requirements. The [executable case](../examples/executable/reasoning-modes/case.eal)
combines seven modes, including a practical judgement with a scoped review.

### What does each challenge address?

| Authored role | Permitted target | Scope of the challenge |
| --- | --- | --- |
| `underminer` | `assumption` or a premise `claim` | Questions a dependency. A targeted claim must be used as a premise by an argument or another objection. |
| `undercutter` | `reasoning` or `argument` | Challenges applications of the shared warrant in scope or one named application, respectively. |
| `rebuttal` | `claim` | Challenges the conclusion, including when another route uses it as a premise. |

A claim can have both a premise use and a conclusion use. Challenges to
that claim still reach all its supporting routes in scope. To challenge a
single application, target the argument with an undercutter. A direct reply
such as `objection reply = [evidence G5] -x> objection R1` retains the
generic form. Raw evidence is outside the target vocabulary.

The target determines attack propagation. The role records the author's
reason for challenging it. No annotation creates a contrary, makes a rule
strict or changes a priority. See [ASPIC+ translation](aspic.md) for formal
attack kinds.

### Authoring and validation

1. Read `eal_describe` or `eal-core describe` for allowed values, method
   constraints and target kinds. Preserve source identifiers. Omit a mode
   when the source gives insufficient grounds for classifying it.
2. Validate the full source with `eal_validate` or `eal-core validate`.
   Recognition accepts a single identifier after the colon so that names
   such as `deductive` remain available. Typed lowering reports
   `UNKNOWN_REASONING_MODE` or `UNKNOWN_OBJECTION_ROLE` at the offending word.
   Static checks report `reasoning_mode_mismatch` or `objection_role_target`.
   Premise use is checked after imports and pattern expansion.
3. Inspect the reachable `reasoning_modes` and `objection_roles` maps in
   `eal_plan`. Assessment and discovery review expose `reasoning.<id>.mode`
   and `objections.<id>.role`. [Packets](packets.md) project the mode onto
   each retained application. The new fields are absent for unannotated
   declarations. Keep the exact source with the assessment.

## Qualifiers

A qualifier names a limit on an inference or conclusion. In the
[bench example](../examples/qualifiers.eal), the gauge reads 12 mm. The
engineer may infer a length of at least 10 mm only if the calibration
covers this reading and limits the total error to 2 mm.

```eal
qualifier Q1 : applicability {
  statement "The calibration covers this reading and bounds total error by 2 mm."
  definitions [range]
  target argument measure
  evidence [calibration]
}
```

Write the fields in this order. The statement must contain text. The optional
`definitions` list identifies the terms it uses. Choose one target.

| Target | Where the limit applies |
| --- | --- |
| `argument` | One named argument |
| `reasoning` | Every argument that uses this warrant |
| `claim` | Every argument for this conclusion |

| Kind | Meaning | Evidence list |
| --- | --- | --- |
| `scope` | Which cases the statement covers | Optional |
| `applicability` | Conditions for using the inference | Required |
| `strength` | How strongly the author states the conclusion | Omit |
| `interpretation` | How to understand the statement | Omit |

A qualifier without evidence has status `declared`. Its words alone cannot
establish a premise, change a priority or assign a probability. A qualifier
with evidence is `satisfied` when all the listed evidence is available in
the conclusion's environment. Otherwise its status is `unavailable` and
the assessment lists the missing evidence. Every applicable evidence
condition must hold. Withdrawal blocks only the affected arguments.
An independent argument can still establish the claim.

The planner includes these observations in its acquisition plan. The native
assessment lists qualifiers and links each affected argument to them.
The conditions are separate from the operands of the reasoning method.
ASPIC+ includes the evidence among the rule's antecedents and retains
the qualifier and its target in the source map. Neither assessment checks
that the evidence expresses the author's intended meaning.

Existing EAL/4 sources can omit qualifiers. A source that uses them requires
a reader that supports this extension. The language header remains `EAL/4`.

## Named definitions

A `definition` gives a term or symbol a meaning within its scope. The optional
`definitions` field identifies the terms used by a claim, assumption, reasoning
declaration, qualifier or another definition. Existing EAL/4 programmes need no changes.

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
propositions, objections and their authored classifications. It excludes source locations, import deployment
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
