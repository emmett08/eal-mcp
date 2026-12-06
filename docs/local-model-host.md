# Run the pinned adapter locally

`eal-model-host` loads the pinned Qwen model and the existing EAL/4 tool-use
LoRA weights, then lets the model propose calls to the native MCP server.
Rust reads the language-independent `.safetensors` files directly and runs
inference, tokenisation and MCP execution without a Python runtime or Python
adapter code.
The host checks each proposal against the discovered schema and authoritative
source, context, assessment time and returned identifiers before dispatch.
In ordinary tasks those checks apply to arguments present in the proposal. An omitted
optional argument retains the native default, including the native assessment
time when `now` is omitted. Requests that require an explicit time therefore
need inspection of the retained arguments and native result. The optional
discovery check below also enforces the requested assessment time.

An MCP client connects to tools. The process running the language model loads
its adapter weights. Connecting an existing client to `eal-mcp` therefore leaves
that client's model configuration under the client's control.
`eal-model-host` supplies a local model process with an explicit, checked bundle.

| Component | Responsibility |
| --- | --- |
| `eal-model-host` | Load the model and adapter, generate JSON tool proposals and retain the run trace |
| `eal-mcp` | Expose EAL operations and enforce the native execution contracts |
| EAL parser and runtime | Parse supplied EAL source, obtain observations and assess declared support |

Candle and the tokenizer inference dependencies belong to the separate
`eal-model-host` crate. Building `eal-mcp` by itself preserves the server's
existing dependency boundary.
Normal builds use the existing workspace default members. Select the model host
explicitly with `-p eal-model-host`; `--workspace` also includes this optional
crate.

## Build and supply the model bundle

Use Rust 1.90.0 from the repository root.

```sh
cargo build --release --locked -p eal-model-host
```

For `run`, build the native server and its companions into the same directory.
The [first-run guide](getting-started.md) explains their responsibilities.

```sh
cargo build --release --locked \
  -p eal-mcp -p eal-runtime -p eal-process \
  -p eal-tool-runtime -p eal-collectors -p eal-cli --bins
```

The MCP client also needs `eal-process-supervisor` beside `eal-model-host`.
The commands above put both binaries in `target/release`. If the client and
native server use separate installation directories, explicitly select the
supervisor before invoking the client:

```sh
export EAL_COMMAND_SUPERVISOR="$PWD/target/release/eal-process-supervisor"
```

The bundle has fixed identities.

| Asset | Accepted identity |
| --- | --- |
| Base model | `Qwen/Qwen2.5-0.5B-Instruct` |
| Base revision | `7ae557604adf67be50417f59c2c2f167def9a775` |
| Adapter | Original `models/eal4-tool-use` directory from the released EAL/4 Rust tool-use adapter |
| Adapter weight SHA-256 | `2630180e0ede1da7036a14a217348a505fcf2b5b8d27d8b89a39db68a5cd2bcf` |

Choose local paths for the base assets and the already extracted adapter.
The fetch helper obtains the pinned base assets. Supply the original adapter
from the earlier release as a local directory.

```sh
mkdir -p .local-model
export EAL_MODEL_BASE="$PWD/.local-model/base"
export EAL_MODEL_ADAPTER="/absolute/path/to/extracted-release/models/eal4-tool-use"

tools/fetch-model-base.sh "$EAL_MODEL_BASE"

target/release/eal-model-host verify \
  --base "$EAL_MODEL_BASE" --adapter "$EAL_MODEL_ADAPTER"
```

The fixed manifest checks every required base and adapter file, including the
configuration, tokenizer and chat-template assets. Keep the bundle files and
any symlink targets immutable throughout verification and loading.
Successful verification establishes bundle identity. It does not establish the correctness of a model
response. The accepted manifest retains the original tool-use adapter.
Experimental recovery-trained weights remain separately labelled in the earlier
release and require their own reviewed integration and validation.

## Exercise local generation

A small message file exercises loading, tokenisation, the chat template and
adapter inference locally. Both `generate` and `run` require a new output path
and preserve existing result files. Choose a fresh output filename when
repeating either command.

```sh
cat > .local-model/messages.json <<'JSON'
[
  {"role":"system","content":"Return one JSON object."},
  {"role":"user","content":"Return {\"finish\":true}."}
]
JSON

target/release/eal-model-host generate \
  --base "$EAL_MODEL_BASE" --adapter "$EAL_MODEL_ADAPTER" \
  --messages .local-model/messages.json \
  --output .local-model/generation.json
```

The `eal.local-generation/1` result includes verified bundle identities,
configuration, generated text, token counts and timing. This command exercises
inference separately from MCP execution.

## Validate an existing EAL document

The following task embeds the existing
[finite-inventory source](../examples/executable/finite-inventory/case.eal).
`jq` fills `state.source` from that file. The source and context are operator
inputs. The explicit time remains a task input, although source validation
itself performs no assessment. The allow-list deliberately exposes one
validation operation for this example.

```sh
jq --rawfile source examples/executable/finite-inventory/case.eal \
  '.state.source = $source' > .local-model/task.json <<'JSON'
{
  "schema": "eal.tool-use-task/1",
  "id": "validate-finite-inventory",
  "request": "Use eal_validate to check the supplied EAL source and return its diagnostics without acquiring observations.",
  "state": {
    "source": "",
    "context": {},
    "claim": "inventory_verified",
    "now": "2026-11-08T12:00:00Z"
  },
  "allowed_tools": ["eal_validate"]
}
JSON

target/release/eal-model-host run \
  --base "$EAL_MODEL_BASE" --adapter "$EAL_MODEL_ADAPTER" \
  --task .local-model/task.json \
  --native-executable "$PWD/target/release/eal-mcp" \
  --workspace "$PWD/.local-model/validation-run" \
  --output .local-model/run.json
```

The task uses actual source text. Model proposals can copy authoritative values
through `{"$state":"source"}` and the corresponding context, time or identifier
references. Successful native responses supply collection and assessment IDs.
The host retains those returned values for later calls and rejects changes to
task-bound arguments.

For acquisition or registered-source workflows, select the operator manifest
with `--registry FILE` and expose registered entries through repeated
`--known-entry ENTRY_ID` options. The [MCP hosting guide](applications.md)
describes their scope. Source validation in this example needs no collector
manifest.

The `eal.local-model-run/1` output retains verified bundle identities,
configuration, initialisation, catalogue and the nested `run` trace.
The outer status describes trace capture. Setup, policy and close errors
can give a failed result and a nonzero exit status. A recorded policy run can
reach its step limit or retain a generation or transport error. Inspect
`run.stop`, admission errors and each native response under
`run.calls[].response.structuredContent`. A `finished` policy run records
the model’s finish decision. Determine operation completion from the actual
native calls and responses. For assessment requests, interpret the native
`valid`, `complete` and claim-status fields to decide what was established.
A completed call can return an unsupported claim or a validation diagnostic.
Uncertain transport outcomes are retained without automatic replay.

## Require discovery review before accepting finish

For an investigation, set `requires_discovery_review` on the task. This option
defaults to false. The following task uses the [retry example](../examples/executable/root-cause/).
Use the verified model bundle described above. Run these commands from the
repository root after building the release binaries.

```sh
mkdir -p .local-model
jq -n --rawfile source examples/executable/root-cause/case.eal '
{
  schema: "eal.tool-use-task/1",
  id: "review-retry-repair",
  request: "Execute repair at the supplied time and review its evidence. Producer p4 specifies milliseconds in schema/retry.json. Replay alone cannot distinguish a seconds decoder from extra scaling or a configured override. The T17 decision trace must establish the conversion and selected path. Check the patch replay and configured control. Identify unresolved alternatives and report what to obtain next if blocked.",
  requires_discovery_review: true,
  allow_discovery_retry: false,
  state: {
    source: $source, context: {}, claim: "repair", now: "2026-11-15T09:01:00Z",
    required_evidence: ["deployment","specification","replay","override","patch_replay","regression"]
  },
  allowed_tools: ["eal_execute","eal_review_discovery"]
}' > .local-model/review-task.json

run=$(mktemp -d "$PWD/.local-model/discovery.XXXXXXXX")
cp examples/executable/root-cause/*.json examples/executable/root-cause/tools.toml "$run/"
target/release/eal-model-host run \
  --base "$EAL_MODEL_BASE" --adapter "$EAL_MODEL_ADAPTER" \
  --task .local-model/review-task.json \
  --native-executable "$PWD/target/release/eal-mcp" \
  --workspace "$run" --registry "$run/tools.toml" --output "$run/run.json"
jq '.run | {stop, accepted_review, review_summary, handoff,
             calls: [.calls[] | {tool, initiated_by}]}' "$run/run.json"
```

To test the missing observation, repeat the commands from `run=$(mktemp …)`
in a fresh directory. After copying the fixtures and before starting the host,
run `mv "$run/override.json" "$run/withheld"`. Check that the host withholds
completion and records a [handover](#resume-an-unfinished-investigation).

The operator chooses the minimum external observations independently of the
argument. Include the evidence IDs for the actual inputs. Here the EAL
calculation `wire_path` reads the external trace `override`. The review checks
the calculation through the argument and requires provenance for `override`.
Supply `state.now` for a historical assessment. Otherwise the server uses
the current time. Keep imports and tool configuration under operator control.

The model sees references to source and context. Put a short, approved account
of the inference in `request`, including the upstream revision, plausible rivals
and the observation that distinguishes them. Keep sensitive values out of
this account. The model can copy the entire list with
`{"$state":"required_evidence"}`, even when the prompt only gives its size.

### Which assessment can finish?

The model must name the task claim in `eal_execute`. For staged work it must
pass the current `collection_id` to `eal_reason`. An operator can supply an
initial collection ID. Each dispatched acquisition supersedes it, including
an attempt that fails. The preceding assessment ID can remain available to
explain history. Reading that explanation cannot change the active collection
or qualify the old assessment for completion. A historical review stays in
the call trace. Only a review of the current assessment can populate
`run.review_summary`.

A model can call `eal_review_discovery` explicitly. If it proposes `finish`
with a complete, current assessment awaiting review, the host spends that
step on the read-only review when the tool is available. It uses the operator's
claim and checks. The trace keeps the original proposal, records the request
in `attempts[].host_action` and marks the call with `initiated_by: "host"`.
The model receives the result and must decide again. A review on the final
step leaves the run at `step_limit`. If the host refuses a subsequent
`finish`, the model receives feedback while steps remain. Two consecutive
refusals of `finish` end a discovery run with `stalled`. The host counts
a dispatched automatic review as a review step. If admission prevents
that dispatch, the request to finish counts as a refusal. A different
proposal breaks the sequence.

The host accepts `finish` only after reviewing an assessment made in this run.
It checks the full server responses for matching collection, assessment, source
including imports, context, methods, assessment time, claim, claim status and
required evidence. Computation must be complete, coverage must be
`covered` and every gap list must be empty. A later acquisition or assessment
reopens the investigation. On success, `run.accepted_review` identifies the
review the host accepted. A subsequent lookup can occupy `run.last_result`.

### Restore access

Set `allow_discovery_retry` to true only when all collectors involved can
safely run again. The host then permits one model-requested repeat of the
latest acquisition after the server retains a missing-file or permission
error. Every failed external observation must have one of these two errors.
The model should wait for evidence that access has improved before proposing
the repeat. The task step limit still applies. An uncertain transport outcome
ends the run.

This limit concerns repeated requests. Reordering object keys or selected
evidence IDs leaves a request equivalent. Different tools or selections can
invoke the same collector. Restrict `allowed_tools` as above when this matters.
Start a new task if a further attempt needs fresh operator approval.

### Resume an unfinished investigation

When a discovery run ends without `finished`, the host constructs
`run.handoff` from the task and the retained trace. This costs no model
step or tool call. Read the following fields together.

| Field in `run.handoff` | How to use it |
| --- | --- |
| `operator_request`, `required_evidence` | Check the original question and the minimum observations the operator required, even if the first model call failed. |
| `question`, `claim`, `stop`, `blocker` | Identify the investigation and why it ended. A step limit can interrupt even a covered review before the model requests completion. |
| `attempted`, `checks` | Follow the tool replies in `run.calls`. A `host_error` outcome means the host rejected the reply. Check rejected proposals and uncertain requests in `run.attempts`. |
| `advice_call` | When present, this zero-based index into `run.calls` identifies the latest advice that matched the current assessment and request. A new collection or assessment attempt clears it, even if that attempt fails. |
| `collection_id`, `collection_origin`, `assessment` | Distinguish a collection supplied at the start (`supplied`) from one obtained during the run (`run`). Check which assessment still applies. |
| `records`, `acquisition_failures` | Inspect the latest applicable collection returned in this run. A successful call can contain a failed observation. Empty lists alone cannot establish success. |
| `findings` | Inspect the gaps, dependencies and claim statuses from the matching current review. A null value means no such review is available. |
| `next_steps` | Decide which suggested checks are relevant and authorised. After an uncertain dispatch, establish what ran and what changed before considering a repeat. |
| `model_report` | Check the model's account independently. This field is null unless the model supplied an explicit stop. |

If `request_omitted` is true, read the original task for the full request.
Check `required_evidence_omitted`, `records_omitted`,
`acquisition_failures_omitted` and
`findings.omitted` for counts. Where present, `collection_call` and
`review_call` index the full replies in `run.calls`, counting from zero.
If you previously read the model's proposal directly from `run.handoff`,
read `run.handoff.model_report` for that proposal. For example, the model
can return the following stop.

```json
{
  "stop": "unavailable",
  "question": "Which conversion supplied the delay for T17?",
  "attempted": "Executed the repair case. The review found no usable decision trace.",
  "blocker": "Obtain the T17 decision trace and check the selected source, decoder unit and scale."
}
```

Use the same fields for `failed`. The host requires non-empty descriptions.
The model sees a short summary of the review. The host derives the handover
from the full matching reply even if the model never proposes a stop.

In the missing-file example, inspect the result after execution and review.

```sh
jq '.run.handoff | {acquisition_failures, next_steps,
     claims: .findings.claims, trace: .findings.evidence.override,
     path: .findings.evidence.wire_path, rival: .findings.objections.bypass}' "$run/run.json"
```

The collector `decision_trace` could not read `override`. The calculation
`wire_path` depends on that same observation. The replay still supports
`diagnosis` as a candidate. The missing selection leaves the configured
delay possible, so `attribution` and `repair` lack support. Restore the
fixture with `mv "$run/withheld" "$run/override.json"` and repeat the host
command in the same workspace with `--output "$run/recovered.json"`.
Check the new collection ID, review and claim status.

For staged work, an applicable retained collection can instead supply
`state.collection_id` in a new task in the same workspace. Allow
`eal_reason` and `eal_review_discovery`. Check observation age and scope
before reuse. A new review must refer to the new run's assessment.

If the CLI can read a discovery task and write a fresh output file, it also
records a handover for `setup_error` and `policy_error`. Inspect the outer `error`.
A policy failure can leave a dispatch count without a complete call trace.
The CLI refuses to overwrite an earlier file. An unreadable task or a failed
output write can prevent a report.

A finished investigation can yield a contested or unsupported claim. Inspect
the actual review response before reporting the result. The [example host
check](../examples/executable/root-cause/#let-the-host-check-the-proposed-conclusion)
also tests support and the direction of the decisive observations. An omission
from both the source and the operator list still needs [independent investigation](root-cause-discovery.md).
A new or amended argument needs a new task with the revised inputs.

To exercise early finish, historical retrieval after a contradictory
measurement and recovery after restoring access, run the scripted tests
against an installed server. They require no model weights.

```sh
EAL_MODEL_NATIVE="$PWD/target/debug/eal-mcp" \
  cargo test --workspace --locked --test native_discovery -- --ignored
```

## Ask for advice on revising the argument

Include `eal_suggest_revisions` explicitly in the operator task's `allowed_tools`
to offer the model [revision advice](revision-advice.md). Adapt the retry task
above before running it in a fresh workspace.

```sh
jq '
  .allowed_tools += ["eal_suggest_revisions"] |
  .state.necessary_conditions = [["wire_path"]] |
  .request += " After execution, ask eal_suggest_revisions whether the repair conclusion can hold without a passing incident path check. Then review discovery."
' .local-model/review-task.json > .local-model/advice-task.json
```

Use `--task .local-model/advice-task.json` in the run command. Offering the
operation leaves the model free to skip it. Check the calls to see whether
it requested advice. An example proposal for this task follows.

```json
{
  "tool": "eal_suggest_revisions",
  "arguments": {
    "source": {"$state": "source"},
    "claim": {"$state": "claim"},
    "assessment_id": {"$state": "assessment_id"},
    "required_evidence": {"$state": "required_evidence"},
    "necessary_conditions": {"$state": "necessary_conditions"}
  }
}
```

An inventory entry such as `override` requires an observation. A measured
negative can satisfy that obligation. Each group in `necessary_conditions`
lists alternatives. The operator expects at least one test in every group
to pass before accepting the target claim. Here the operator requires `wire_path` to pass
before relying on `repair`. The adviser checks this expectation. Adding a
condition to an advice request leaves both the argument and the host's finish
rule unchanged. Enforce any indispensable condition separately in the
argument and in the decision to act.

For advice, copy the task's lists whenever supplied. Omit either list if the
operator left it out. The model cannot substitute new obligations. The task
can also fix `max_suggestions` (1–100). Include that field by reference if set.
Discovery tasks still require an inventory and an assessment from this run.
Outside discovery mode, both lists are optional and the operator may supply a
retained assessment ID alongside its exact source and claim. This historical
lookup leaves the active identifiers unchanged. Check the assessed
`collection_id` (null when the assessment used no collection). The prompt
marks oversized IDs as omitted. Its `collection_relation` compares that ID
with the task state (`same_as_task`, `different_from_task` or
`no_task_collection`). A matching collection alone cannot establish that
the context or assessment time applies to a new question.

For assessments made in this run, the host also checks the returned assessment
identity, claim status and completion flag. Once the host dispatches a new
collection or assessment, the earlier ID no longer qualifies for advice,
even if the attempt fails. Obtain another assessment or start a separate
historical task. Uncertain transport ends the run.

The next prompt receives a bounded sample. `report_omitted_suggestions`
counts suggestions the service left out. `report_budget_limited` indicates
that the response size limited the list. `model_omitted_suggestions` counts
additional suggestions omitted from the prompt. The host checks every
suggestion before taking the sample. It records `host_error` and withholds
advice if the reply fails these checks. Another collection or assessment,
or a lookup that changes the active IDs, removes the old advice from
subsequent prompts. The call trace retains it for inspection.

Check `unmet_condition_count` even when no route fits the search budget or
no suggestion fits the prompt. It counts groups without a passing alternative.
Condition indices start at zero in the report's sorted, deduplicated groups.
Read `analysis_complete` and `analysis_limit_count`, then inspect all limits
in `run.calls[].response.structuredContent` before acting.

Advice cannot replace discovery review, select a collection, revise the source
or authorise a conclusion. A covered review can coexist with a suggestion
to repair an inference. Check the affected declarations and test any revision
in a fresh task, including a case that should retain its previous conclusion.

## Select an observational catalogue scope

The default catalogue follows native discovery and any operator `allowed_tools`.
The [revision adviser](#ask-for-advice-on-revising-the-argument) is the exception.
It requires an explicit listing so existing prompts keep their original scope.
`--evidence-guided` adds an opt-in scope for observational workflows. It hides
tools whose required retained identifier is absent and offers `eal_reason` only
when an authoritative collection ID is known. The offered subset changes after
successful calls return identifiers.

Native reasoning also permits an omitted collection ID. Baseline mode preserves
that native operation, including no-collection reasoning. Choose baseline mode
for such tasks. Evidence guidance intentionally narrows the operator's admitted
operations. It uses host state and discovered schemas and preserves submitted
arguments. When discovery review is also enabled, the host can initiate the
read-only review described above within the same catalogue restrictions.

The host uses the baseline tool-use prompt and the pinned repetition penalty.
System-prefix caching is enabled by default. `--no-prefix-cache` provides the
uncached configuration. `--max-steps`, `--max-new-tokens` and `--timeout-secs`
bound policy execution and native requests. Steps must be between 1 and 32.
The rendered prompt and generated
output share a 4,096-token limit, with at most 512 generated tokens. These
controls establish operational limits. Loader availability and bundle
verification provide no accuracy gain by themselves.

## Build on Apple Silicon

Install the Xcode command-line tools if needed and use the pinned Rust toolchain.
The CPU build uses the same command as above.

```sh
xcode-select --install
rustup toolchain install 1.90.0 --profile minimal
cargo build --release --locked -p eal-model-host
```

CPU float32 is the reference configuration exercised on Linux. Apple Silicon
build instructions and the optional Metal backend require validation on the
chosen Mac. The available CPU measurements provide no Metal performance result.

```sh
cargo build --release --locked -p eal-model-host --features metal

target/release/eal-model-host generate \
  --base "$EAL_MODEL_BASE" --adapter "$EAL_MODEL_ADAPTER" \
  --messages .local-model/messages.json \
  --device metal --precision f32 \
  --output .local-model/generation-metal.json
```

The `run` command accepts the same device and precision options.
The implementation uses Candle, Hugging Face Tokenizers and MiniJinja, with
native tokenisation and platform dependencies described in the
[attribution notices](../THIRD_PARTY_NOTICES.md#local-model-host).

## Scope of the model path

This integration loads previously trained LoRA assets for EAL/4 MCP JSON tool
use. The model and host runtime are Rust. EAL grammar recognition and source
validation remain in the native parser and runtime. Model output uses greedy
token selection with the pinned repetition penalty. EAL source authoring,
model training and token-level grammar-constrained generation remain separate
capabilities.

## Verify the installed model and MCP path

The default test suite needs no model download. After building release binaries
and supplying the pinned assets, run the explicitly ignored installed-path test.
It checks an actual model-selected native validation, exact source reuse, native
validity and refusal to overwrite an existing trace. This single validation task
is an integration check rather than a tool-use accuracy benchmark.

```sh
EAL_MODEL_HOST_BIN="$PWD/target/release/eal-model-host" \
EAL_MODEL_NATIVE="$PWD/target/release/eal-mcp" \
cargo test --locked -p eal-model-host --test local_model_smoke -- --ignored
```

Export `EAL_MODEL_BASE` and `EAL_MODEL_ADAPTER` as shown above before this command.
The test runs Rust binaries and uses no Python runtime.
