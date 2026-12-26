# Share an assessment without losing its qualifications

[Documentation](index.md) · [Applications](applications.md) · [Coordination](coordination.md)

An assessment may contain more source, observations and diagnostics than a reader
or model needs in one interaction. A packet gives that consumer a bounded view,
while retaining the status and qualifications required to interpret it. The
stored assessment remains the source of the result. Enlarging or retrieving a
packet changes its presentation, not the underlying evidence or assessment time.

`AssessmentPacketBuilder` projects selected claims from a valid assessment. It
retains their statements, status, typed result comparison, support and challenge
references, and an explicit prose-verification flag. Traversal follows premise
claims, alternative arguments, assumptions, objections, backing and evidence
within declared bounds. A formal result does not by itself verify that the
statement accurately describes the proposition.

When a source declares [reasoning modes or objection roles](language-v4.md#reasoning-modes-and-objection-roles),
a retained argument includes `reasoning_mode` from its warrant and a retained
objection includes `role`. A consumer can read these fields alongside the
method result, target and status. Absence leaves the classification unspecified.
A role on a premise claim is checked against the full programme during validation.
A bounded packet can omit the route that uses that premise.

A claim can face an objection even when nobody has supplied an argument
for it. The builder follows objections to every premise it reaches, including
premises used by an objection. It also follows replies. Each traversal visits
a node once, even when several routes share a premise or form a cycle. An
independent route can support the selected conclusion while an alternative
depends on a disputed premise.

The observation list for a claim can include evidence used to challenge it.
The list alone cannot tell a reader which route cites each item. To attribute
a reading to a particular argument or objection, use the authorised full
explanation for the same assessment and inspect that declaration's dependencies.

## Read completeness before interpreting a result

Current packets use `EAL/assessment-packet/4`. Read the required Boolean
`complete` to determine whether computation finished. When it is false, every
selected claim carries `assessment_complete=false`. Both qualifications survive
the compact navigation fallback. A complete computation can still leave the
claim unsupported.

`summary_complete` describes coverage of the selected packet view. A true value
means the builder retained the eligible detail within that view. It says
nothing about raw observations, excluded fields, unrelated claims or whether
the computation finished. A false value directs the reader to `omitted`.
Counts refer to entries or references removed at each limit. For example, one
argument may lose both its section entry and a reference in a claim. Summing
those counts would double count the argument.

### Check the selected claim’s result condition

For a simple comparison such as `result lower >= 0`, the selected claim’s
`typed_result` gives the field, operator, threshold and unit. A compound
condition such as `result lower >= 0 and lower < 1` needs both tests.
The packet cannot express that conjunction in a single comparison. The
builder omits the condition, counts it in `omitted.typed_results` and sets
`summary_complete=false`. The same rule applies if any comparison field
falls outside the projection limits. The count covers selected claims.
Premise summaries contain only their status, statement and qualifications.

An expression can contain private values. An authorised reviewer can inspect
the full explanation for the same assessment. Increasing the byte allowance
cannot add the expression to the packet. Earlier version 4 builders could
omit these comparisons without a count. Retrieve a fresh projection when
the decision depends on an absent condition.

### Read a method comparison

`arguments[argument_id].method_result.require_results` gives the first 16
method requirements in declaration order. Each position refers to the same
index in the stored argument's `reasoning_result.predicates`. An authorised
operator can use the assessment ID, argument ID and index to inspect its full
diagnostic. Diagnostic text can contain private observation values.

| Outcome | What the reviewer can infer |
| --- | --- |
| `met` | The method produced a comparable result that met this condition. |
| `not_met` | The comparison ran and the result failed this condition. |
| `unresolved` | The assessment cannot establish a comparable result for this condition. |

A method can finish while one comparison remains unresolved. For example,
a lower bound of 0.005 fails the condition that it exceed 0.8. Dividing by zero
before that comparison leaves the condition unresolved. The first finding
bears on the threshold. The second calls for checking the expression and inputs.

If only the seventeenth comparison fails, the visible array can contain sixteen
`met` results. The method then has `require_omitted=1`, the packet counts
that loss in `omitted.method_requirements` and `summary_complete` is false.
A method that never ran may have no result array. A larger byte allowance
cannot lift the 16-test limit. Check for omissions
before deciding whether the displayed route explains the claim status.

### Read older results

Projection of a retained assessment uses the current packet format. When an
older predicate lacks the comparability flag, true still establishes `met`.
False covers both a negative and an undefined comparison, so it becomes
`unresolved`. Reassessment can distinguish the two when the required evidence
and matching method revision are available.

Model context admission also reads previously issued version 2 (completed)
and version 3 (incomplete) packets, and legacy unversioned completed inputs.
It converts their `require_holds` booleans using the same conservative rule.
Older projections could drop details without counting them. Their converted
context carries `summary_complete=false` and `omitted.legacy_projection=1`
even when the original packet claimed full coverage. Request a fresh projection
of the retained assessment for current omission accounting when its registry
is available. Unknown versions
and contradictory qualifications fail admission.

### Which details can appear?

Method entries retain status, bounded identities, provenance digests, admitted
scalar outputs, binding qualifications and predicate outcomes. Output paths come
from configured method contracts, with built-in declarations as a fallback.
An extension without a contract contributes no output values. Dynamic map paths
ending in `.*` are excluded because their keys could disclose input labels.
A fixed set of built-in scalar qualifications is also retained.

Raw observations, process streams, complete source, formal queries, arbitrary
extension fields and diagnostic prose stay outside the packet. Each packet
identifies its stored assessment and links to the full explanation, providing an
explicit way for an authorised operator to inspect the omitted material.

## Choose a presentation budget

The default `PacketLimits` describe a compact result suitable for one retrieval:

| Limit | Default |
| --- | ---: |
| Compact UTF-8 JSON | 16 KiB |
| Selected claims | 16 |
| Arguments | 24 |
| Objections | 32 |
| Assumptions | 32 |
| Evidence entries | 48 |
| Method outputs | 16 |
| Availability or predicate diagnostics | 6 |
| Observation links per claim | 16 |
| Statement bytes | 1,024 |

Configurable count limits range from 1 through 128 and statement limits from 1 through 4,096
bytes. The total byte allowance must be at least 4,096. The packet builder
expands at most 128 arguments and 128 objections. It counts unexpanded arguments
in `premise_traversal`. Objections beyond that limit count towards the omitted
objection entries. The builder gives priority to supported and contested
arguments and to active objections. Each claim's observation list follows
the same links with a separate limit of 256 distinct nodes. A cut there adds
one to `claim_dependency_routes` for that claim.

A truncated statement ends on a UTF-8 boundary, reports its omitted byte count
and sets `prose_verified=false`. A missing statement is an explicit omission.
Dropped routes, diagnostics and references appear in `omitted` and make
`summary_complete=false`. The packet counts dropped claim links under their
field names. It counts shortened argument premises, objection premises and
objection attackers separately. Each of these nested lists admits at most 16
references. `method_outputs` counts eligible scalar outputs beyond the output
limit. Traversal and section limits can prevent the builder from reaching
additional items, so counts describe the cuts the builder actually encountered.

When the detailed packet exceeds the allowance, the builder reserves every
selected claim's status, assessment qualifications, stored identities and
explanation link. It uses the remaining bytes for selected statements with
their verification, typed qualifications and challenge identifiers, followed by whole sections for
objections, assumptions, premise claims, arguments and evidence, then additional
selected-claim references. A section that exceeds the remaining space is omitted.
The omission count for that section is included when it fits.
The packet reports `summary_complete=false` and `omitted.details="packet_byte_limit"`.
Request a larger projection of the same assessment for details excluded by the byte limit.
Two partial tiers can contain different groups because the higher allowance
can admit a higher-priority group. Check the fields required for the decision
at each tier. If even the reserved fields exceed the allowance, request fewer
claims.

## Retrieve a registered result again

A registered MCP client retains `entry_id`, `assessment_id` and `claim` from
`eal_assess_known`. It can later pass those identifiers to `eal_get_known_packet`.
The returned `EAL/registered-packet/1` envelope includes the packet, source,
context and method identities, status and original `assessed_at`.

`eal_assess_known`, `eal_get_known_packet` and the operator's `eal_packet` accept
optional presentation limits:

```json
{"max_bytes": 8192, "max_statement_bytes": 512}
```

`max_bytes` ranges from 4,096 through 65,536 and `max_statement_bytes` from 1
through 4,096. Omission uses defaults of 16,384 and 1,024. Empty options preserve
the default projection. Unknown fields and non-integer values are rejected before
acquisition. The budget counts compact JSON UTF-8 bytes. MCP framing and the
registered envelope add overhead, and bytes are not model tokens.

If an 8 KiB response reports `packet_byte_limit`, retrieve the same stored result
with a larger allowance:

```json
{
  "entry_id": "demo",
  "assessment_id": "ASSESSMENT_ID_FROM_RESPONSE",
  "claim": "works",
  "packet_limits": {"max_bytes": 65536, "max_statement_bytes": 4096}
}
```

Retrieval requires an exposed entry, a claim selected in the exact registered
source and method revision, and a stored context fingerprint matching the entry.
Historical source revisions remain retrievable without refreshing current files.
The projecting runtime must still have the assessment's method registry because
its output contracts determine what may be disclosed. Removing the method
can prevent projection even while the original assessment remains in the store.
Restoring the exact registry allows retrieval at the original assessment time.

Retrieval performs no collection or reassessment. Observation ages and freshness
remain classifications at the original assessment time. Call `eal_assess_known`
for a current result. A larger byte or statement allowance can recover details
omitted for those reasons, while count and traversal ceilings still apply. Raw
observations, arbitrary method fields and unrelated claims stay outside the
registered response. `full_explanation` remains an operator capability.

Embedded consumers use `ReasoningService::packet_with_limits`,
`RegisteredAssessmentHost::retrieve_packet` and
`RegisteredAssessmentOptions::packet_limits`. The caller of the registered host
must enforce its entry allowlist. The host also decides when to discard or
restore conversation context.

## Request claim results for a model

On `eal_assess_known` and `eal_get_known_packet`, use `"view":"claims"` when the
question depends on the assessed claim and its premises. Both tools return the
same `EAL/registered-claims/1` shape. Forward the MCP `structuredContent` once.
For example, a host that needs the historical scope can retrieve it before
asking the model to decide a current case.

```json
{"entry_id":"demo","assessment_id":"ASSESSMENT_ID_FROM_RESPONSE","claim":"works","view":"claims","packet_limits":{"max_bytes":4096}}
```

`claim_result` and `premise_claims` carry the retained statements, their statuses
and prose qualifications. A supported claim with `prose_verified:false` still
has an unchecked correspondence between the authored statement and the formal
claim. An unsupported claim alone cannot establish its opposite.
`assessment_complete` describes the computation. `packet_summary_complete` and
`packet_omitted` describe the underlying bounded packet. A partial packet can
contain every statement a particular question needs. Inspect the relevant IDs,
statements and truncation flags before relying on them.

Use the returned `entry_id`, `assessment_id` and `claim` with the default
`"view":"packet"` for argument routes, method outputs, observation times or
evidence about why a predicate failed. Both views use the same allowlisted
historical result. A host can request a larger packet if details were omitted.

When a decision depends on observations made after the stored assessment, a
host can assess the new observations against an executable policy. The
[lookup handover example](../examples/executable/lookup-handover/) checks the
paired requests and replies for a declared time window. The
[model comparisons](../experiments/registered-packet-delivery/) quantify the
difference between historical retrieval and evaluating the supplied rows.
The measured requests used earlier packet and report implementations.
Changes to the bytes sent to a model need separate cost measurements.

## Prepare model input from the retained result

`ModelContextBuilder` accepts a registered assessment with a checked packet.
For version 4 it checks the assessment identifier, each retained claim's
status, statement field and prose qualification, and the omission information.
A missing statement has a null value and an omission. The byte limit can also
leave entire dependency sections out. These shape checks rely on the caller
to supply a packet built from the stored assessment. Only that assessment can
establish whether an objection was left out upstream.

The context preserves statements, scalar method outputs, qualifications and omissions,
replaces observation references with evidence IDs and removes opaque observation
IDs. `ModelContextAdapter::prepare` returns an `EAL/model-context/3` envelope with
`assessment`, `context` and `messages`. Send the `messages` array to the model.
Retain the assessment references separately for later retrieval. Sending the
whole inspection envelope would repeat the context in several representations.

An optional collection must match the assessment's collection ID, source and
canonical context fingerprint. Every projected observation must have the assessed
evidence's run ID. Age uses original `collected_at`, including reused observations.
Successful records retain observation time, age and freshness. Failed acquisition
retains its attempt time and `no_observation`. If an unavailable parent stopped
evaluation before the child record was examined, the packet retains
`dependency_unavailable` and leaves out that record's identifier and time.
A referenced observation must still match the assessment. Invalid timestamps
remain explicit.

The builder assigns evidence requirements according to their retained meaning:

| Outcome | Condition |
| --- | --- |
| `met` | Evidence is available. |
| `not_met` | Its sole issue is `predicate_not_met`, and no availability issues were omitted. |
| `unresolved` | Availability or a decisive predicate result remains unavailable. |

Evaluation, projection and context admission share a closed issue vocabulary.
`dependency_unavailable` means a missing, invalid or stale upstream dependency.
`predicate_unresolved` means the predicate could not be decided. Neither is a
measured negative. Scoped-review and pure-derivation integrity failures retain
`invalid_observation`, and original-age failures retain `stale_observation`.
Predicate diagnostics can include `invalid_expression`. An empty diagnostic path
identifies the whole authored expression without disclosing its source text.

The availability-issue omission count applies to the packet as a whole. If it is
positive, every unavailable entry stays unresolved because the consumer cannot
determine which qualification was omitted. This can withhold a definite negative
for another unavailable entry. Available evidence remains met, and complete pure
predicate failures remain not met. An unsupported claim establishes neither its
opposite nor a missing observation. `CONTEXT_INSTRUCTION` communicates these
interpretation rules to the model adapter.

## Keep the store boundary authoritative

Admission checks finite JSON, depth 128 and a 64 MiB input envelope before
recursive copying. It checks projected field shapes, bounded metadata,
correspondence, prose qualifications and agreement between omissions and
completeness. Unknown availability issues, nested raw payloads and malformed
groups fail admission.

These shape checks cannot authenticate an arbitrary caller-supplied `Value`,
verify authored prose or rerun a method. The service obtains assessment and
collection from its durable store. The context builder relies on the packet
builder and configured registry to admit method outputs. That ownership chain
is what makes a projected value interpretable as a retained assessment result.

Native checks cover projection, extension output allowlists, finite/depth limits,
forged fields, false and zero scalar outputs, original ages, and the distinctions
between negative, stale and missing evidence. The
[interface contracts](interface-contracts.md) explain where those checks belong,
and [development](development.md) gives the required verification commands.
