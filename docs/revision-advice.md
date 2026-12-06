# Which inference should change after an assessment?

An argument can support a conclusion through several routes. Suppose one
route requires the incident trace and another relies on a replay alone. The
investigator can collect the trace, discover that it contradicts the proposed
cause and still obtain support through the replay. The [worked comparison](../examples/executable/root-cause/)
demonstrates this problem and tests two corrections.

Use the operator tool `eal_suggest_revisions` to inspect a retained assessment.
It identifies the declaration to examine, the result or structural difference
that prompted the suggestion, an action and a way to test it. A useful outcome
can be to keep the source and withdraw the conclusion. Preserve the question,
contrary observations and original acceptance criteria when comparing revisions.

## Ask about a particular claim

Supply the exact assessed `source`, the stored `assessment_id` and the target
`claim`. Use the same workspace, imports and method registry. The text host
accepts the same fields with `operation` set to `suggest_revisions`. For
example, after the [T17 walkthrough](../examples/executable/root-cause/)
has produced `current.json`, run this inside its private working directory.

```sh
jq --rawfile source case.eal '{
  operation:"suggest_revisions",
  source:$source,
  assessment_id,
  claim:"attribution",
  required_evidence:["deployment","specification","replay","override"],
  necessary_conditions:[["wire_path"]],
  max_suggestions:10
}' current.json > advice-request.json
eal-host --workspace "$PWD" --registry "$PWD/tools.toml" < advice-request.json
```

The operation reads the full stored assessment and its associated collection,
when present. It checks the source digest including imported contents and the
method registry fingerprint. It leaves observations, source, assessment and
completion decisions unchanged. It cannot check whether a historical result
still describes the deployed system. It runs no collector, method or model.

| Optional field | Meaning |
| --- | --- |
| `required_evidence` | Independent inventory of tool observations, as in [discovery review](root-cause-discovery.md). Omission or an empty list yields `evidence_coverage: "no_inventory"`. An undeclared ID here can reveal a missing declaration. |
| `necessary_conditions` | Groups of declared evidence IDs. The caller expects at least one member of **each** group to meet its own predicates for the target claim to deserve support. Omit or supply `[]` to make no such assertion. Empty groups and unknown IDs are errors. |
| `max_suggestions` | Return the first 1 to 100 items in priority order. Defaults to 20. |

The observation `override` records whether the scheduler used a configured
delay. A measured false value can fulfil the request for an observation.
The derived test `wire_path` also checks which value was selected, the decoder
unit, multiplier and resulting delay. The caller requires this test to pass
before attributing the incident to the unit defect.

If either of two independent records can establish the path and the build must
also match, use a condition such as
`[["wire_path","audited_path"],["deployment"]]` with all three IDs declared.
Check that each alternative establishes the intended fact. Conditions express
the caller's expectation for analysis. To enforce it, encode it on the relevant
routes and check it in the decision to act.

## Interpret the result

`EAL/revision-advice/1` echoes the assessment, collection, source, context,
method and time identities. The report normalises lists and alternatives by
sorting and removing duplicates. `condition_results` maps each named evidence
test to `met`, `not_met` or `unresolved` at assessment time.
`unmet_condition_indices` lists every group with no passing alternative,
even when the search stops early. Indices start at zero in the returned
`necessary_conditions`. Check the individual results before interpreting a
group. An unresolved test can still pass once the missing evidence arrives.

| Field | Question answered |
| --- | --- |
| `assessment_complete` and `claim_status` | Did evaluation finish and what did it conclude under the authored rules? |
| `evidence_coverage` | When an inventory was supplied, did the discovery checks cover it and settle the declared tests? |
| `analysis_complete`, `analysis_limits` | Did the adviser finish its implemented checks on a complete assessment within the traversal allowance? |
| `omitted_suggestions`, `suggestions_complete` | How many generated items did the count or size limit exclude? The flag also requires complete analysis. When traversal stops early, further findings are unknown. |
| `report_budget_limited` | Did the record size, depth or node limit shorten the list further? The adviser keeps whole items in priority order. If the report cannot fit even with an empty list, the operation returns an error. |

Each item gives a stable `rule`, a `basis`, a `target`, supporting details in
`observed`, a `finding`, a proposed `action` and a `verify` test. Smaller
priority numbers come first. Priority describes the kind of finding. It
estimates neither incident severity nor probability. Follow IDs into
`eal_explain` for the same assessment. The report omits raw observation values.
Keep the report in the operator workspace since identifiers and field names
can themselves disclose information.

For a declared target, `location` identifies the composed declaration's source
span. Lines and Unicode scalar columns start at one. The end is exclusive.
A null file identifies the supplied root. For generated declarations inspect
the application and its pattern before editing. An undeclared target has no
location. A rule can identify an argument at the root of a longer problematic
derivation. Follow its witness to find the premise that warrants revision.

| Finding | What to do |
| --- | --- |
| `required_condition_bypassed` | A complete assessment supports the claim through the reported arguments although no alternative in one caller condition passed. Inspect the failed or unresolved result and check that the caller's condition is warranted. |
| `support_without_required_result` | The same discrepancy is known at the claim level, but the search could not trace a complete route. Inspect the retained explanation before attributing the discrepancy to a particular argument. |
| `possible_condition_bypass` | A structural route omits the explicit positive requirement. Other predicates, methods or objections could still prevent support. Test the route under changed observations. |
| `compare_support_routes` | Two applications with the same conclusion, reasoning and binding cite different direct inputs, one a strict subset of the other. Check whether the additional test is indispensable or the shorter argument has independent justification. |
| Inventory, acquisition, scope or method gap | Inspect the identified source, time, binding or comparison. Resolve the earliest missing input. An undefined comparison leaves the question open. |
| Failed positive requirement | Preserve the adverse observation. Identify the prediction it contradicts. Narrow or withdraw the affected inference where appropriate. |
| Active, undecided or incompletely tested objection | Trace the competing predictions and replies. Obtain a distinguishing observation before dismissing a rival. |

### How the route check works

For each group the adviser searches for a derivation that avoids all of its
explicit positive tests. Direct evidence, reasoning backing and validation of
an assumed condition count. A premise can have several supplying arguments.
An argument survives the search only if every premise has a surviving route.
Using another observation as data through `bind` can preserve a measured
negative. An objection can also use an observation that the positive route
never requires to pass.

An observed finding uses supported arguments in the retained assessment,
which already accounts for challenges. A structural finding can include
inactive routes. Neither calculation simulates a different incident. The
search checks observed discrepancies first, keeps one witness per premise
and bounds work using `composed_edges`. A witness illustrates a route.
Other derivations may exist. Method indices start at zero.

Inspect per-item omission counts even when all suggestions fit. Each route
detail list shows at most 16 whole identifiers totalling at most 2,048 UTF-8
bytes. Use the condition index to recover the full group. Diagnostics show
up to eight direct predicate failures. A null failure omission count means
the retained assessment lacks the detail needed to count them.

### Check what the source leaves implicit

`independent_checks` gives questions for the investigator. They are separate
from findings about the current assessment. An empty suggestion list establishes
only that the implemented checks found nothing within scope. The adviser
cannot verify a prose warrant, discover every omitted dependency, decide that
a different observation is equivalent or certify causal attribution. It uses
the authored assessment. Any separate ASPIC+ result retains its own semantics.

Before revising, identify which change in evidence should reverse the decision.
Preserve one case where the conclusion should hold. Test a contrary observation
and a genuinely unavailable observation separately. Validate and plan a revised
source, obtain applicable evidence, reassess and compare the results and
objections with the earlier assessment. State explicitly if the question changed.

The [local model host](local-model-host.md#ask-for-advice-on-revising-the-argument)
offers advice when the operator lists the tool. Inspect the full trace for
material omitted from the model's view. Advice cannot discharge a discovery
review. Registered clients keep their restricted catalogue.
