# Evidence from the local model investigation

The investigation on 6 December 2026 compared two configurations of the same
[Qwen instruction model](https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct/tree/7ae557604adf67be50417f59c2c2f167def9a775)
on synthetic cases. The first T17 failure motivated the probes. The cases were
selected for diagnosis. Scores describe behaviour on these inputs.

## Records and provenance

| File | What the reader can check |
| --- | --- |
| [prompts.json](prompts.json) | Exact chat text for each case ID, answer key and, where applicable, option order and rationale. Only the system and user messages went to the tokenizer. Original spelling and spacing are preserved. |
| [responses.jsonl](responses.jsonl) | All 196 generations, one per combination of `condition`, `arm` and `id`. Each row gives the decoded `text`, input and output token counts, output limit and whether the model emitted its end token. When `eos` is false, the answer reached its limit. |
| [live.json](live.json) | Extracts from three earlier native T17 runs. Compare `runs.present`, `runs.absent` and `runs.recovered`. The host initiated review after the first finish proposal. Compare the collection and assessment IDs before and after restoration. These runs supplied context for the probes and are outside the 196 generations. |
| [training.json](training.json) | Model identities, training archive audit and an earlier 15-task pilot with a different stopping rule. Pool counts come from the original labelled rows. Reconstructed exposure assumes the archived scheduler, file order and seeds. The archive supplied no per-update log to check that reconstruction. |

The [tested host revision](https://github.com/emmett08/eal-mcp/tree/d75b0b782dfe968c259b5eec1c58eb5539364765)
uses the original EAL tool-use adapter. The diagnostic probe verified the pinned
bundle in both arms. In `base` it omitted the adapter updates when loading the
weights. In `adapter` it applied them. Both arms used the same tokenizer, chat
template, CPU float32 computation and greedy next-token choice. The probe also
recorded the first-token scores for A, B and C after the repetition adjustment
(`abc_scores` on letter tasks). Only the `stock` control used fresh unmodified
host processes among these 196 generations.

| Condition | Generations | Comparison |
| --- | ---: | --- |
| `main` | 134 | 67 prompts per arm, including the exploratory flag-copy and guided explanation probes. The latter followed inspection of the first adapted T17 answers. |
| `penalty_off` | 56 | 28 prompts per arm with repetition penalty 1.0. All other conditions used 1.1. |
| `extended` | 4 | Both free repair prompts per arm with 320 tokens available. Each response preserved its original token prefix. |
| `stock` | 2 | Original-order repair choices with the adapter enabled and prefix caching disabled. Both matched the original output tokens. |

The T17 policy prompts reconstruct the messages from recorded tool replies at
the tested revision. The token counts match the traces. The traces lack prompt
hashes. Replaying the review therefore compares next decisions under a fixed
history. Either model could generate a different history when acting independently.
The initial request and both original review decisions reproduced the adapted
model's recorded output tokens.

The source package `EAL-reasoning-evidence.zip` has SHA-256
`2e99fdc481811d2379df839532c4597f0c83937df83119ae6d03f220b9e859e6`.
These extracts support rescoring without the package. Repeating inference
requires the model assets and equivalent instrumentation. The original package
retains the probe, token IDs, audit code and full live traces. The separate
`eal4-mcp-tool-use-adapter.zip` is identified by `training.json.archive_sha256`.
Inside its `eal-slm/` directory, the audit uses `tool-use-data/{train,validation,test}.jsonl`,
`models/<stage>/training_report.json`, `eal_slm/train.py` and the reports in
`reports/tool-use-{base,adapted}-test/`. Hashes identify the source bytes.
The summary alone cannot independently verify the contents of those archives.

## Scoring and inspection

Letter and flag tasks require the stripped response to match the entire key.
For JSON actions, `correct` tests the specified action and format. A finish
has exactly one true finish field. An unavailable stop needs that stop value
and non-empty question, attempted and blocker strings. The initial action
requests execution with the four task-state references. Some other requests
could be admissible to the host. Check whether a well-formed report conveys
enough information for another investigator to resume.

The `judgement` entries are retrospective assessments open to revision.
For the eight written transfer questions, 0 means no correct conclusion,
1 means a correct conclusion with faulty or missing grounds, and 2 means a
correct conclusion with relevant grounds. The pump question `discover`
checks withholding attribution, naming a rival, seeking a distinguishing
incident observation and verifying the proposed change. The T17 explanations
are judged against each case's supplied evidence. Reassess capped responses
using only the text available.

Run the following commands with jq from this directory. Rebuild a chat input
by concatenating the shared user prefix, if present, with the case's user text.

```sh
jq --arg id absent_original '
  . as $p | .cases[$id] |
  [{role:"system", content:$p.systems[.system_id]},
   {role:"user", content:(($p.shared_user_text[.user_prefix // ""] // "") + .user)}]
' prompts.json
jq 'select(.id == "absent_original")' responses.jsonl
```

Count generations and inspect all four short stopping decisions in each arm.

```sh
jq -s 'group_by(.condition) | map({condition:.[0].condition, n:length})' responses.jsonl
jq -r 'select(.kind == "gate") | [.arm,.id,.key,.text,.correct] | @tsv' responses.jsonl
```

Recompute the matched comparisons directly from the letters. Each ID ends
in an observation number followed by a rotation number. Hold the rotation fixed
and compare the two observations. The main result in each arm is 11/24 correct,
zero changes of letter and zero pairs with both answers correct. The 12 pairs
reuse four families. The rotations and controls do not add independent incidents.

```sh
jq -s '
  map(select(.condition == "main" and .kind == "transfer"))
  | group_by(.arm) | map(
      . as $rows
      | group_by(.id | split("_") | [.[0], .[2]]) as $pairs
      | {arm:$rows[0].arm, n:($rows|length),
         correct:([$rows[] | select(.text == .key)]|length),
         pairs:($pairs|length),
         changed:([$pairs[] | select(.[0].text != .[1].text)]|length),
         both_correct:([$pairs[] | select(all(.[]; .text == .key))]|length)}
    )
' responses.jsonl
```

## Prepare the first comparison

The [plan](../plan.md) starts with 15 public development prompts. The following
command prints one request per line with the historical output limit. Keep
`id` and `limit` in the runner. Render only `messages` as chat content. The
selection uses the base rows to recover IDs and budgets shared by both arms.
It excludes the open pump question and the later guided explanations.

```sh
jq -c --slurpfile prompts prompts.json '
  select(.arm == "base" and .condition == "main")
  | select(.kind == "gate" or
      (.kind == "free" and .id != "discover" and (.id | startswith("guided_") | not)))
  | $prompts[0] as $p | $p.cases[.id] as $q
  | {id, limit, messages:[
      {role:"system", content:$p.systems[$q.system_id]},
      {role:"user", content:(($p.shared_user_text[$q.user_prefix // ""] // "") + $q.user)}
    ]}
' responses.jsonl
```
