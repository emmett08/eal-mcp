# Registered evidence delivery

These experiments compare the released registered MCP packet with a revised
implementation. The studies measure two operations. In historical handover,
a receiver reads an earlier assessment and decides whether new
observations meet its policy. In the rule and ledger studies, the runtime
evaluates the current observations before the receiver sees the claim statuses.

The [identity manifest](identities.json) gives the archive digest, the measured
server digest, each measured source path and digest, and the separate replay
revisions and binaries. The matching source revision identifies five files.
The measured server digest identifies the executable used for the calls. Run
`python3 check_identity.py` here to check both identities and the archive.

The primary handover comparison made 48 provider calls. The archive's
`handover/primary.json` records the tracked base `b91d3c0f` and identifies
the measured candidate server by its SHA-256 (prefix `59cd9deb`). All five
recorded candidate source hashes match the corresponding files at
[`a684903`](https://github.com/emmett08/eal-mcp/commit/a68490367fc0e74e01e9c86fe5a47ae48d3eb27b).
The released implementation used the base revision.

In a later replay at `50622119`, the candidate server had SHA-256 prefix
`7e3f97f5`. Across the packet studies, the native hosts reproduced all 96
retained retrieval responses byte for byte. The replay made zero provider
calls. See `projection-final-manifest.json` for the binary and source hashes,
counts and per-study comparisons. The model scores and costs below describe
the original requests.

## Method

We froze case inputs, assignments, response formats and exact scoring rules
before each set of provider calls. The dated models were
`gpt-5.4-nano-2026-03-17` and `gpt-5.4-mini-2026-03-17`. Each assignment used
one Responses API call. The prose controls received the facts and rules and
were prompted for JSON. The structured controls received the same facts and
rules with the provider's strict response schema. MCP receivers used the same
strict schema. The host prefetched registered evidence through native stdio.
Packet and claims-view arms forwarded the returned structured content once.
The current-handover example rendered an application-specific report from that
content. This measures a host that requests
required evidence. A model deciding whether to call an optional tool is a
different workflow.

Token totals include input and output across **all assignments** in each cell.
Reasoning tokens are included in output. Estimated USD multiplies uncached
input, cached input and output by their respective list rates. Local collection,
computation and the cost of writing an executable rule are outside that
estimate. The model-only controls had no calculator or code executor. The cases
are synthetic and correlated within families. The fractions describe these
cases. [Nano pricing](https://developers.openai.com/api/docs/models/gpt-5.4-nano)
and [mini pricing](https://developers.openai.com/api/docs/models/gpt-5.4-mini).

## Historical handover

The original FitM receiver study scored prose 4/4 and MCP 0/4. Two nano
receivers skipped the optional retrieval. Two mini receivers got a 4,096-byte
projection with none of six historical statements. The next tier carried all
six. [Original experiment and follow-up](https://github.com/emmett08/FitM/pull/84).

The new trial crossed two historical policies with four new tables of
paired requests and replies. The policies used different lookup modes and
time windows. Each policy made two closures permissible. Full credit required
the scope and both time bounds, the action, the exact set of qualifying
attempts and no unsupported attribution of cause.

| Historical material presented to nano, reasoning off | Exact / 8 | Unsupported closures / 4 adverse | Total tokens | Estimated USD |
| --- | ---: | ---: | ---: | ---: |
| Prose | 1 | 4 | 4,687 | 0.001533 |
| Prose with strict output | 2 | 3 | 5,451 | 0.001539 |
| Released 4 KiB packet | 0 | 0 | 7,592 | 0.001985 |
| Released 16 KiB packet | 2 | 3 | 19,048 | 0.002001 |
| Refactored 4 KiB packet | 1 | 3 | 13,614 | 0.003170 |
| Refactored 4 KiB claims view | 3 | 4 | 7,049 | 0.001856 |

Both refactored views delivered six of six statements in both dossiers. Nano
recovered the scope on all eight claims-view trials, then closed all four
adverse cases. The old tight packet produced eight abstentions. The claims
view used 63.0% fewer total tokens than the working 16 KiB packet. Caching on
the larger input reduced the difference in provider cost to 7.2%. A separate
48-call development run preceded this primary comparison. The development
claims view scored 2/8 with four unsupported closures. Both runs are retained.

### Apply the scope to the current observations

A supplementary comparison on the same eight cases gave both workflows the
same explicit, machine-readable policy and the same paired current records.
A policy specified the mode, route, trace, change time and cutoff. Each
request had to start after the change, with its own matching HTTP 200 reply
arriving by the cutoff. Every record was synthetic. Both arms used the same
strict output schema and nano with reasoning off.

| Workflow | Exact / 8 | Correct action / 8 | Correct witness set / 8 | Unsupported closures / 4 adverse | Total tokens | Estimated USD |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Direct structured scope and raw attempts | 3 | 8 | 3 | 0 | 3,577 | 0.001162 |
| Native current assessment and compact report | 8 | 8 | 8 | 0 | 3,527 | 0.001142 |

The native assessment matched all eight dispositions and witness sets.
With the model, the measured reports yielded five additional correct witness
sets and saved 50 tokens against the matched control. The same cases had
informed the example's design. Each supplied an authoritative policy,
correct pairings and declared coverage through the cutoff. All eight
dispositions were resolved. The scores leave open how well a receiver
can reconstruct a missing pairing, detect incomplete coverage or extract
the policy from prose.

The archive retains the measured reports in `handover/checked-native.json`.
The [earlier example](https://github.com/emmett08/eal-mcp/tree/2088bcfe72591c5b9bfc58b7e8206c84fd452710/examples/executable/lookup-handover)
contains the corresponding preparer and renderer. The
[current example](../../examples/executable/lookup-handover/) also exposes
the disposition claim's status and prose qualification. Its report separates
the limit on causal attribution from the decision, including unresolved
cases. Estimating its token cost requires measuring the revised requests.

## Current observations assessed by native rules

Twelve cases in four families covered arithmetic identities, bounds, eligibility
exclusions and matching identifiers. The evaluator required the decision and
the exact set of decisive rule IDs. All native packets already fit in 4 KiB on
the released implementation. This allows the effect of the claims view on token
usage to be measured against a working native control.

| Receiver input | Effort | Exact / 12 | Total tokens | Estimated USD |
| --- | --- | ---: | ---: | ---: |
| Nano prose | none | 0 | 4,137 | 0.001130 |
| Nano strict structured output | none | 1 | 4,749 | 0.001202 |
| Nano released 4 KiB packet | none | 12 | 16,967 | 0.003686 |
| Nano refactored claims view | none | 12 | 5,546 | 0.001402 |
| Nano prose | low | 11 | 6,398 | 0.003956 |
| Nano strict structured output | low | 11 | 7,028 | 0.004051 |
| Nano released 4 KiB packet | low | 12 | 17,451 | 0.004291 |
| Nano refactored claims view | low | 12 | 5,910 | 0.001857 |
| Mini strict structured output | low | 11 | 6,378 | 0.011792 |

The released 4 KiB, released 16 KiB and refactored default views supplied the
same bytes for each case and scored 12/12 at both efforts. The claims view
reduced nano input from 16,688 to 5,267 tokens at each effort. On these compact
inputs, prose with reasoning off used fewer tokens than the claims view and
made more errors. Across the 12 cases, nano with the claims view and reasoning
off cost 88.1% less than mini with structured output and low effort.

## Effect of observation volume

Each of eight inventory ledgers was assessed at 8 and 64 rows. The short
ledger was the prefix of the long one. The evaluator required the disposition
and all decisive gate identifiers. Each size had four eligible and four
ineligible cases. The rules operated on the same recorded quantities in all
arms. The MCP host performed the sums locally before sending the results.

| Receiver input | 8 rows, exact / 8 | 8 rows, tokens | 64 rows, exact / 8 | 64 rows, tokens | 64 rows, estimated USD |
| --- | ---: | ---: | ---: | ---: | ---: |
| Nano prose, none | 2 | 2,511 | 0 | 5,200 | 0.001250 |
| Nano strict output, none | 0 | 2,915 | 1 | 5,598 | 0.001286 |
| Nano released packet, none | 8 | 11,162 | 8 | 11,179 | 0.002427 |
| Nano claims view, none | 8 | 3,544 | 8 | 3,550 | 0.000901 |
| Mini strict output, low | 8 | 4,143 | 3 | 11,685 | 0.032183 |

On 64-row ledgers the nano claims view used 31.7% fewer total tokens than
nano prose and 36.6% fewer than nano with strict output. On 8-row ledgers it
used more than both controls. The primary output limit was 800 tokens for
each model. Five mini responses reached this limit on the longer ledgers and
were scored as incomplete.

We reran all eight longer ledgers with a 4,096-token output limit for both
mini/low with strict output and nano/none with the claims view. Both completed
all eight. Mini scored 6/8 at an estimated $0.0308595. Nano scored 8/8 at
$0.0009011. This follow-up tests sensitivity to the output cap on the same
ledgers with fresh model responses.


## Inspect the observations

The [trial table](trials.csv) lists all 364 provider calls, including development,
the primary handover comparison and the two follow-up comparisons. Its `exact`
column is the study-specific full-credit score. The
[evidence archive](evidence.zip) includes the frozen assignments, inputs,
native presentations, model answers, per-call usage and replay records. It
has SHA-256 `7e7beef9f0560ce2eb5074bd40dc4b3ed1d416abc82ca9eed96487d64d9dbcb5`.

Use `unzip -l evidence.zip` to list the studies. In the three-gate and ledger
studies, `protocol.json` contains the inputs, rules and expected outcomes. The native
source and model presentations are in `native-packets.jsonl`. Answers and usage
are in `model-receipts.jsonl`. The handover files
preserve their historical and current assessments separately. Each trial's
SHA-256 identifies the submitted request bytes.
