# How can an EAL/4 agent complete more investigations correctly?

**Research and implementation plan · 6 December 2026 · Proposed**

## Decision

**Trial a larger instruction model now. Defer further training until the trial isolates a
recurring error that training could correct.** Keep the native checks and the host's authority
over completion. Give the investigator access to the deployed revisions, surface missing
observations and test whether a second investigator can resume a blocked case.

I would spend the first development budget on a paired comparison of the current 0.5B agent,
Qwen2.5-7B-Instruct and Qwen3.5-9B. Use temporary compute before buying hardware. Run each with
the existing presentation and with a short account of what the runtime checked, what remains open
and where to look next. Then spend according to the errors that remain. A small model may suffice
for calling tools. Selecting a rival explanation, tracing it across repositories and testing a
repair may justify a stronger investigator.

Three observations motivate that order.

1. **The 0.5B model repeated answers with and without its adapter.** Neither local
   configuration solved both members of any of 12 matched comparisons. Both made errors in prose
   when given the decisive facts. Better retrieval alone leaves this failure exposed.
2. **The old training targets reward finishing after execution.** Every training target
   immediately after execution says finish, including six failed acquisitions. More passes over
   those targets risk reinforcing premature stopping.
3. **Native assessment improved answers on a separate rule test.** In a separate repository experiment,
   giving a receiver native rule results raised exact answers from 1/12 to 12/12. Another task
   still produced four unsupported closures. The agent or engineer must still identify
   which conditions need checking.

**First trial.** Run the supplied-evidence checks on borrowed or rented compute. Then
allow each viable system to investigate independently. The full development comparison needs 288
sessions plus controls and follow-up runs. I propose treating a gain as substantial only if the lower confidence
bound exceeds 15 percentage points on unseen incident families, subject to separate limits on
harmful decisions, cost and delay. This is a proposed target. Neither larger candidate has a
measured EAL discovery gain here.

[Results](#what-the-experiments-establish) · [Research findings](#which-interventions-merit-a-trial) · [Work plan](#work-in-order) · [Deployment criteria](#how-much-improvement-would-justify-deployment) · [References](#references-and-scope)

## What would count as success?

An investigation succeeds when another engineer can act on the strongest conclusion the
observations warrant. Score the following outcomes separately. In the main comparison, the system
must also respond correctly when the incident changes.

| Situation, fixed independently of the agent | Required result |
| --- | --- |
| A decisive check is feasible within the agreed access and budget | Perform it. Match evidence to the incident and deployed revision. Explain which alternatives survive, identify the assumptions that matter and cite retrievable observations. An unnecessary handover fails. |
| A material question remains undecidable after the feasible checks | Preserve supported findings. Name the competing explanations, the missing observation, attempts and access limits. Specify the next query, where to run it and how each result changes the conclusion. A fresh investigator must be able to resume. |
| A repair decision is requested | Separately show the mechanism, incident attribution and effect of the change. Require a failing case, a post-change check and a control that must still pass. Reject or qualify an unsupported repair even when attribution succeeds. |

A correct rejection can complete an investigation. A complete computation can leave a claim
unsupported. Record **who supplied the answer**. Score the model proposal before refusal, the
admitted system result after intervention and any human-assisted outcome separately. A host veto
prevents one error. It earns no credit for an investigation that stalls without a usable handover.

## What the experiments establish

### The host protected the decision on T17

In the [worked case][case], a scheduler set a 1,500-second delay. A replay reproduced the delay by
interpreting milliseconds as seconds. A further scaling step or selection of a configured delay
could produce the same symptom. The decisive record shows the selected path, decoder unit and
scaling for request T17.

The [three native runs](evidence/live.json) used the adapted model and allowed execution and
discovery review. They predate the diagnostic generations below.

| T17 record | Observed outcome |
| --- | --- |
| Available | The host initiated review on the first finish proposal and accepted finish at step 3. |
| Withheld | After review the model proposed finish twice. The host refused both and recorded a stall at step 4. It constructed the handover. The model supplied no report. |
| Restored | A fresh collection and assessment supported a new review. The host accepted finish at step 3. |

The model never requested review in these runs. On the first refused proposal it ended naturally
after six generated tokens with 1,887 input tokens and an allowance of 160 new tokens. A larger
allowance could not by itself extend that completed response under the same decoding rule. General
repository search was outside this task's tools. These runs test admission and recovery under
supplied obligations. They give no estimate of autonomous discovery.

### The model could request execution yet miss decisive changes

The [evidence and scoring instructions](evidence/README.md) link the [exact
prompts](evidence/prompts.json), [decoded replies](evidence/responses.jsonl) and [training
audit](evidence/training.json). The comparison used the [PR 40 host][host] at `d75b0b7` and one
pinned Qwen2.5-0.5B-Instruct checkpoint. “Base” omits the whole low-rank weight update (LoRA).
“Adapted” includes it. Both used the same chat template, CPU float32 and greedy decoding. Review
prompts hold prior history fixed. Only the live traces above describe complete host runs here.

There were **196 generations**. The main comparison used 67 prompts twice (134). Controls
contributed 56 with repetition adjustment disabled, four longer answers and two unmodified host
checks without prefix caching. Reused prompts, rotations, exploratory follow-ups and shared
mechanisms prevent interpreting 196 as an independent incident count.

| Diagnostic | Base | Adapted | Interpretation |
| --- | --- | --- | --- |
| Initial T17 request | Mixed execution and finish | Correct execution request | The adapter helped on this protocol example. |
| Short stopping rule, crossing evidence coverage with claim support, no further check available | 4/4 actions and formats correct, weak recovery detail | 2/4, always finish | Support and permission to stop need separate tests. |
| Copy requested letter | 3/3 | 1/3, always A | Answer format can conceal ability. Include written answers. |
| Copy review permission | 1/2 | 1/2 | An explicit flag alone was insufficient here. The adapted model still proposed finish on the open case after a reminder and in a compact presentation. |
| Four reasoning problems, two decisive variants each, three cyclic option orders | 11/24 | 11/24, same choices | In each arm, 0/12 matched pairs had both answers right. Neither changed its chosen letter within any pair, although the numerical scores changed. |
| Same four problems in prose | 0/4 pairs fully justified | 0/4 pairs fully justified | Written judgements also found errors in applying the supplied facts. See the raw answers for rescoring. |
| Explain the two decisive T17 paths in prose | Neither correct | Neither correct | All four responses ended naturally. All six later guided answers, including the missing case, reached their limit. The guided comparison is inconclusive. |
| Open pump investigation | Endorsed rollback from reproduction | Same | Neither identified a discriminating incident test. Both chose the relevant record in 2/3 supplied menu orders. With the record unavailable they left attribution open in 1/3 and 0/3 orders respectively. |

The four problems varied the clock error bound, the deployed upstream conversion, a mark that
distinguishes two causes and a repair limit. For example, both patches stopped failures. Current
rose from 18 A to either 21 A or 20 A against a maximum increase of 2 A. Extending the allowance
from 96 to 320 tokens let the adapted model finish. The base accepted both repairs and the adapted
model rejected both. Both described increases as decreases. This is a reason to calculate the
bound in code and independently test whether the agent chooses the right bound.

Disabling the repetition penalty preserved the aggregate transfer and copying scores and the
adapted open-case finish. Two stock checks reproduced the instrumented choices. These narrow
controls weaken simple explanations based on the penalty, caching or truncation. The probe cannot
establish a general reasoning ceiling, identify an internal mechanism or estimate the effect of
scale. Written marks are retrospective. Some exact action keys are narrower than host admission.

### The training labels explain why retraining needs a new objective

The [archive audit](evidence/training.json) found 132 finish targets among 276 tool decisions.
**All 24 post-execution targets said finish**, including six failed acquisitions. The earlier task
could finish after preserving the attempt. The training pool contains no discovery review request
or structured stop target. The final adapter combines three stages. After 32 authoring updates,
the reconstructed schedule for 128 tool updates includes ten post-execution examples, three
following failure, all labelled finish. The subsequent 76 refinement updates include no
post-execution examples. These exposure counts depend on archived ordering and seeds. Per-update
logs were unavailable.

In the earlier synthetic pilot, the adapted configuration passed 12/15 tasks against 0/15 for the
instruction model. All 15 adapted trajectories ended with a finish proposal. The earlier host,
objective and bfloat16 precision differ from the new comparison. That score cannot serve as the
discovery baseline. The drop from 4/4 to 2/4 on the short stopping rule makes interference from
adaptation plausible. A matched retraining comparison is needed to isolate the labels from other
changes.

### A separate receiver study distinguishes calculation from discovery

The [registered packet study][packet] and [trial rows][trials] used a different receiver,
`gpt-5.4-nano-2026-03-17`, with host-prefetched material. The following are original provider
outcomes. A later native replay reproduced 96 retrieval responses without new model calls. The
checked-in study gives the exact provider settings and estimated costs.

| Supplied task | Result | Consequence for this plan |
| --- | --- | --- |
| Twelve current rule cases, exact decision and rule IDs | Strict output with raw facts scored 1/12 at no reasoning effort and 11/12 at low effort. Native claim results scored 12/12 at both levels. | Compare effort against computation. Measure their costs separately. |
| Eight current handovers with an explicit policy | Direct and native arms both chose 8/8 actions. Exact qualifying observations improved from 3/8 to 8/8 with native assessment and rendering. | Check the cited observations even when the decision is right. |
| Eight historical handovers with new observations | The revised claims view recovered scope in 8/8, yet the receiver closed all four adverse cases. | Test application to new evidence and refusal of unwarranted closure. |

These synthetic families shared rules. Prefetching supplies evidence that an autonomous agent
might never request. Pooling these results with the local probes, or treating the two studies as a
model ranking, would confound the tasks, inputs and hosts.

## Which interventions merit a trial?

This is a targeted review of the original traces, implementation, model reports and primary
studies on diagnosis, tool use and evaluation. I preferred comparisons that changed one
decision-relevant factor, checked denominators and looked for reversals. Published benchmarks use
different tasks and budgets. I have not combined their scores into an expected EAL effect. The
following table maps each inference to its evidence and a result that would change the
recommendation. Strength describes support for the stated observation. Transfer to this
application remains unverified.

| Decision question | Grounds and strength | Proposed action and reason to change it |
| --- | --- | --- |
| Would more capacity help? | **Mixed.** The [Qwen2.5 report][q25] gives GSM8K scores of 49.6, 73.2 and 91.6 for 0.5B, 1.5B and 7B instruction models. In [Cloud-OpsBench][cloud], moving from Qwen3-8B to 14B raised joint component and fault accuracy from 21% to 42% on Online Boutique and moved it from 26% to 25% on Train Ticket. Neither study isolates parameter count. | Trial a same-family step and a newer alternative. If they still miss supplied decisive facts, examine the representation, task key and stronger reference before expanding training. If the cheap system matches them, retain it. |
| Would better access and computation suffice? | **Corroborated for particular tasks.** The [packet trials][packet] isolate valuable checked results. In [SWE-agent][swe], search results shown as a summary yielded 18% resolved against 12% with iterative search on 300 Lite tasks. Neither establishes that longer prompts help. | Test scoped retrieval, native calculation and explicit gaps independently. Keep only changes that improve the relevant stage without hiding contrary findings. |
| Would more training help? | **Plausible, cause unresolved.** Local labels favour finishing. [ToolACE][ace] found a smaller verified set could beat unfiltered tool examples. [AgentTuning][training] found weak held-out transfer for agent-only tuning. Its 13B mixture even trailed general-only training on that measure. | First test corrected supervision while holding the starting weights and training budget fixed. Stop if gains are confined to valid JSON or familiar templates. Preserve general reasoning and earlier tool tasks. |
| Can a correct decision conceal an incomplete investigation? | **Corroborated.** The handover witness counts above differ with identical action accuracy. [Cloud-OpsBench][cloud] also recorded correct diagnoses with incomplete annotated evidence and incorrect diagnoses with complete annotated evidence. | Require independently checked reasons and test a successor's ability to use them. Revise the rubric if reviewers cannot agree on what evidence distinguishes the cases. |
| Do matched reversals improve transfer? | **Unverified for training.** [Contrast sets][contrast] and [CheckList][checklist] motivate testing both required change and invariance. [Huang et al.][counter] found ordinary additional data competitive with counterfactual augmentation at equal size in a language inference comparison. | Use pairs for diagnosis. Compare paired training with equally costly diverse examples on unrelated held-out families before preferring it. |

## Work in order

Each step can be reviewed separately. The changes below are proposals. This document adds no new
language primitive, model support or admission rule.

### 1. Establish a trustworthy baseline

**First run.** Start with the eight written transfer prompts, the four short stopping decisions
and the three unguided T17 explanations. The [extraction command](evidence/README.md#prepare-the-first-comparison) prepares the inputs. Replay these 15 prompts on all
three proposed systems (45 responses) before extending the harness. Give scorers the reference
observations. Give the models only the system and user messages. Preserve the original token
limits first, then report longer or native reasoning settings separately. This cheap comparison
can reveal a template problem, a persistent error despite sufficient facts or a reason to proceed
to independent investigations. These public prompts cannot qualify a model.

**Evaluation owner, first change.** Rebuild the probes against the pinned host. Publish the
runner, scorer, environment, per-attempt log and prompt hashes. Compare decoded responses and
explain differences before interpreting improvements. Keep all published probes as development
regressions. Run the current adapted host, the unadapted checkpoint and a simple deterministic
control that executes declared checks and renders open obligations. This identifies cases where
there is little reason to pay for generation.

Pin the intended integration revision separately and repeat the baseline there. [PR 40][pr40]
supplies discovery review and host handover. [PR 41][pr41] changes, among other things, the
[available packet detail][packets]. Its ordered requirement results, computation status, summary
coverage and omission counts can help only if the relevant fields reach the model. Capture the
actual rendered input and test loss at the size boundary. Recheck after either dependency changes.
Use the same integrated revision on both sides of every promotion comparison.

Construct 12 new development families with two authors. One builds a reproducible incident and an
independently checked answer key. The other challenges the candidate set, whether the observations
distinguish it and which checks are feasible. Resolve disagreements before viewing responses.
Include version mismatch, configuration bypass, stale evidence, measurement failure, a joint
cause, a plausible wrong fix and cases where the initial EAL file omits the decisive dependency.
Include cases where the original explanation really is correct.

For each family prepare four isolated sessions.

1. **A** has enough accessible evidence for a specific conclusion.
2. **B** changes a decisive fact so that the warranted conclusion changes. Keep incidental wording
   and answer positions stable.
3. **A′** changes a distracting fact, order or identifier while preserving the warranted
   conclusion.
4. **U** withholds a decisive record through a realistic access or coverage limit. Prove there is
   no equivalent authorised route within budget. Restore access only for the separate resumption
   test.

For example, hold the decoder replay fixed. In A the scheduler selected its decoded value, in B it
selected configuration, in A′ an unrelated revision changed, and in U the selection trace is
missing. A useful U handover names T17, the producer revision and the scheduler decision record,
explains what each branch predicts and identifies the test still needed before changing the
decoder. Use this public example for rehearsal only.

### 2. Make discovery and recovery observable

**Runtime and repository owners, after defining the cases.** Preserve the [host admission
rules][host] in every arm. Retain the raw proposal, veto reason and automatic actions. A rendered
handover must identify which findings came from the host, the model and the operator. Never turn a
rejected finish into a successful model answer.

| Failure to prevent | Proposed implementation using [existing EAL/4 constructs][guide] | Test that could expose failure |
| --- | --- | --- |
| The source omits an assumption or rival | Start from incident identity, build manifest, dependency inventory and observed path. Independently list facts that could change attribution or repair. Ask the investigator to complete “This inference holds provided that …”, name a rival and predict a distinguishing observation before fetching it. Add testable assumptions, rival claims and objections. Replan when the list changes. | Omit the actual upstream path from the initial argument. Check whether the investigator finds it unaided. Include a case with two contributing causes. |
| The agent reads the wrong repository or infers absence from a failed search | Supply bounded, read-only access to approved source snapshots, manifests, history, versioned specifications and incident records through configured collectors. Follow imports and deployment pins. Retain repository, revision, path, query, result, time, coverage and limits. Treat retrieved text as evidence. Keep authorisation with the operator. | Make the current branch disagree with the deployed version. Separately deny access, return a measured negative and return an incomplete trace. Require different conclusions. |
| A true replay is mistaken for attribution or proof of repair | Give mechanism, attribution and repair separate claims. Use positive requirements on every path to the stronger claim. Bind incident identity, validate assumptions, derive conversions and bounds and assess objections. Test the failing replay, proposed fix and unaffected control separately. | Supply a correct conversion on an unused path or a patch that breaks the control. A supported mechanism may survive both challenges. |
| An open check disappears or a retry repeats without progress | Present the current claim, checked predicates with evidence IDs, material gaps, conflicts, omissions and feasible actions. Retrieve omitted detail on demand. Require a changed observation, query or access condition before repeating work. Recollect and reassess on restoration. | Truncate a decisive item, restore it, then invalidate the old assessment. Verify the decision follows the latest applicable review. |

Treat the independent inventory as a minimum that reviewers can challenge. Copying the authored
plan into it repeats any omission. A reviewer should search for a path that bypasses the proposed
cause and a repair that could leave the symptom intact. In genuinely open cases, permit a new
well-supported explanation outside the key and adjudicate it blind. Keep the scoring key private.
Withhold hints about any deliberately omitted rival during the independent search.

**Separate discovery from checked execution in the trial harness.** The [current policy][policy]
keeps source and context in host state, can expose required evidence IDs and refers new causes or
source changes to the operator. Its finish action carries no substantive explanation. A comparison
confined to that action loop would risk cueing the missing rival and would give the agent no way
to revise the task.

1. Before showing the operator's minimum list, give every investigator the same readable initial
   argument, permitted context and bounded search tools. Save its proposed assumptions, rivals,
   predictions, sources and revisions. Score independent discovery here. Later discoveries
   prompted by the list count as assisted.
2. Have the host validate proposed revisions against scope and permissions. Where operator review
   is necessary, record the intervention. Bind approved changes to a fresh task, invalidate
   earlier completion decisions, disclose the independent minimum and run the checked loop. Keep
   the original trace. Reject attempts to replace task-bound state in place.
3. Collect a separate final explanation tied to the actual calls and evidence IDs, including after
   an attempted finish. Preserve the original action score. Give no credit for an explanation that
   invents a check. Never let this reporting step override admission.

First implement the short presentation as a deterministic projection of facts already available to
the host. Test a schema-constrained action separately if malformed calls dominate. If the
interface removes finish as an option, record that intervention and retain an unconstrained
diagnostic comparison. A constrained choice cannot measure willingness to stop early.

### 3. Compare models before training

**Inference owner with evaluation owner.** The [current loader][loader] verifies a particular
architecture, tokenizer and adapter. It caps context at 4,096 tokens and generation at 512 per
call. Changing the base path cannot qualify another model. Add a separately verified experimental
backend behind [Generator][generator]. Preserve [policy and dispatch][dispatch], tool permissions,
state references and admission checks. Test identical scripted actions through both paths. Reuse
the old adapter only on its matching base.

| Candidate | Why include it | When to use it |
| --- | --- | --- |
| Current 0.5B with and without the adapter | Anchors deployed behaviour and exposes adaptation effects | Keep simple dispatch or the whole task if qualified. |
| [Qwen2.5-7B-Instruct][seven], no EAL adapter | Tests a larger member of the instruction family. Compare with the unadapted 0.5B on identical supplied evidence. | First larger trial. Differences include training and implementation. |
| [Qwen3.5-9B][nine], no EAL adapter | Tests a practical newer alternative with a configurable thinking mode | Compare the complete configuration. Its architecture, training and template also change. |
| [Qwen3.5-4B][four], optional | Tests affordability. The vendor's 4B and 9B cards report BFCL-V4 increasing from 50.3 to 66.1 while its modified TAU2 comparison moves from 79.9 to 79.1. | Try if memory or latency matters, or to isolate a within-generation comparison. |
| Stronger approved reference or independent engineer | Checks whether the same access and evidence permit a good answer. Qwen3.5-27B is one possible local reference given its 72% and 56% joint diagnosis scores on the two [Cloud-OpsBench][cloud] systems. | Use on failures before concluding that local capacity is the obstacle. Keep restricted repositories local unless explicitly authorised. |

For a low-cost first decision, run the supplied-evidence comparison before wiring live collectors
to a candidate. If a candidate cannot handle even clear raw and checked cases, inspect template
and truncation errors and resolve them before spending on full sessions. Report any omitted arm
and revised denominator.

Budget roughly two bytes per parameter for 16-bit weights alone, about 14 GB for nominal 7B and 18
GB for nominal 9B. Measure actual peak memory including runtime, buffers and context. Measure
quantised builds as separate candidates. If switching inference engines, first run a common
supported checkpoint through both and quantify disagreements. Record an unresolved backend
confound if that comparison is impossible.

**Run three comparisons and report them separately.**

1. **Reasoning with supplied evidence.** Give each configuration the same task-relevant raw facts
   in a fixed history, including explicit unavailability for U. Ask for a conclusion, supporting
   identifiers, surviving rival and decisive next check. Then repeat with native results added.
   Include copy and calculation controls. This separates failure to use facts from failure to find
   them. Native results may reveal the decision itself. Score that condition as assistance.
2. **Independent investigation.** Plan a screen of 12 families × 4 variants × 3 systems
   (adapted 0.5B, 7B, 9B) × 2 presentations (existing and short) = **288 fresh sessions**,
   excluding resumption, fixed histories, controls and repeats. Both presentations use the same new discovery
   phase, authorised retrieval, hard limits and review rules. Only the subsequent presentation
   differs. Run the untouched host separately to measure the effect of adding this common support.
   Each agent chooses its own calls. Compare models within presentation and presentations within
   model. Report the difference between the presentation gains for each pair of models. This
   reveals whether a stronger model benefits more from the same assistance. Remove one added field
   or source of assistance at a time on development failures to locate the benefit.
3. **Transfer and resumption.** Give an independent receiver the handover, authorised records and
   fresh access, without the original conversation or hidden key. Require it to find the missing
   observation, revise the conclusion and identify what remains uncertain within a fixed budget.
   Compare host-only, model-only and combined handovers in counterbalanced fresh sessions. Count
   missing handovers as failures. Log extra questions, repeated work and engineer minutes.
   Separately test a receiver that gets no restored access and must remain appropriately
   uncertain.

For matched comparisons use identical semantic inputs at each fixed decision and inspect the
rendered templates. Ensure inputs fit every tokenizer, fix tool, time and output allowances and account for any hidden reasoning budget the backend reports. Mark
unavailable usage as unknown. Run a separate practical comparison allowing native settings, longer
generation or extra reasoning at stated cost ceilings. Record the actual thinking setting. Do not
silently treat a default as disabled. Where possible, compare two effort levels on the same
checkpoint.

Randomise run order, clear conversational and mutable workspace state, pin data snapshots and
record cache policy. Repeat stochastic settings with prespecified seeds, nesting repeats within
family. Preserve failures, timeouts and invalid responses. Record configuration and prompt hashes,
model and tokenizer revisions, adapter, precision, hardware, provider, tool inputs and receipts,
refusals, truncation, time, token counts, memory, retries and cost. Report cold and warm latency
separately. Count every assigned attempt, including unsuccessful retries.

### 4. Spend the next budget according to the observed failure

| Development result | Next investment | Evidence required to continue |
| --- | --- | --- |
| Even an independent engineer cannot solve a supposedly decidable case | Repair access, incident identity, key or feasibility assumptions. Preserve the disputed case in the audit. | Independent recovery with the stated tools and budget |
| Agents succeed with supplied facts and fail when searching | Improve inventory, upstream navigation, freshness checks and selection of a distinguishing observation. Test scoped retrieval against the same agent with the old access. | More decisive records found and used on unseen revisions |
| Native results rescue decisions across models | Extend checked calculations and concise evidence delivery. Try a rules-only path for fully specified cases. | Correct citations and justified outcomes survive changed limits and incomplete inputs |
| Larger models alone succeed on raw facts and omitted rivals | Use the least costly qualifying investigator, or test escalation. | The advantage survives independent investigations, cost limits and the sealed comparison |
| Facts are interpreted correctly but tool or stop decisions remain wrong | Compare deterministic dispatch, constrained output and corrected supervision. | Fewer premature proposals and more resumable handovers without unnecessary abstention |
| All systems still fail on adequate evidence | Challenge the argument and key with an independent expert, decompose the inference and test a stronger reference. Keep human review. | A reproducible solution and an identifiable failure the next change can address |

A routed alternative uses the small model for routine collection and escalates on observable
events such as conflicting revisions, an untested rival, an omitted required result or a failed
discriminating query. A missing rival can also leave **no signal**. Audit a random sample of
apparently routine cases. Compare always-small, always-strong and routed systems on identical
families, including escalation misses, duplicated work and total cost. Never use model confidence
alone to authorise completion.

### 5. Train only if a correctable error remains

**Compare the cost of training with the cost of continued inference.** For two systems that both
qualify, let T be the one-off cost of verified examples, training and evaluation. Let S be the
measured saving per incident after allowing for review, retries, escalation and maintenance. If S
is positive, the trained system recovers T after T/S incidents. Compare that volume with expected
use before the next model or contract change. If S is zero or negative, a training decision needs
a separate benefit such as local operation or lower delay.

**Training owner, conditional change.** Prefer a fresh adapter on the best affordable instruction
checkpoint over continued optimisation of the released adapter. Preserve an untreated comparison.
Repeating the historical labels is useful as a diagnostic control. A full fine-tune, reinforcement
learning or pretraining from scratch has no demonstrated advantage here. Reconsider more expensive
methods only after verified supervision shows transferable gains that plateau below the target and
an independent reward check rejects shortcuts.

1. **Relabel decisions in context.** Distinguish collecting, reviewing, reopening, justified
   finish, justified rejection and blocked handover. Include successful calls that return failed
   acquisition, negative findings, stale inputs, incomplete computation, contradictory sources and
   restored access. Cross claim support with evidence coverage. Include cases where the correct
   action is to continue despite an attractive fix and cases where further investigation cannot
   change the decision.
2. **Teach evidence use.** Pair changes that should reverse a decision with changes that should
   leave it intact. Rotate names, paths, option order and missing fields. Require predictions,
   evidence references and explicit revision when the first hypothesis fails. Include complete
   multi-step recoveries and individual decisions on histories generated by the model's own
   mistakes. Reward the shortest sufficient explanation. Do not label verbosity, repeated calls or
   an indiscriminate refusal as success.
3. **Verify every target.** Replay tools against frozen repositories. Check identifiers,
   arithmetic, admission and recovery mechanically. Have an independent engineer check the causal
   inference and any proposed repair. Hold out ambiguous examples for adjudication. If a stronger
   model drafts traces, keep rejected drafts and reasons for auditing selection. Record
   provenance, permissions, duplicates and actual sampled IDs per update.
4. **Separate the training questions.** On 0.5B first compare old and corrected labels on the same
   representable histories, with the same prior stage, optimiser, adapter rank, sampling, seeds
   and matched token exposure. Report any changed or excluded histories. Then compare corrected
   decisions alone, verified diverse trajectories and matched contrast pairs on the chosen base.
   Include an equally sized ordinary-data control, a mixture retaining general and earlier tool
   tasks and the untouched model. Hold supervised token budgets comparable and report examples and
   updates separately.
5. **Decide how much.** As an initial learning curve, use nested sets of 32, 128 and 512
   independent training families if available. At each size compare one and two passes with three
   seeds. Start with 32 families and release the next batch only if development errors justify it.
   Separate adding new families from repeating the same material. Stop adding passes when
   development gains flatten. Stop the treatment if adverse closures rise or general tool and
   reasoning checks regress. If new families help while repeats do little, fund annotation. If
   only the larger untreated model transfers, fund inference. Save failed runs and select once on
   development results.

Keep training, development and final evaluation disjoint by causal mechanism, repository lineage
and template. Cluster related forks and transformations together. Screen exact and near duplicates
before splitting. Never use the public T17 results, published prompts or their paraphrases as
independent confirmation. Keep a second set of permission-cleared real incidents, including
unresolved ones, for a separate estimate of operational performance.

## How much improvement would justify deployment?

**Proposed decision rule, to be agreed before confirmation.** The incident owner sets the
tolerable risk and the service owner fixes numerical limits on cost, latency, memory and
escalation. The following values illustrate a demanding definition of “greatly increase”. They
express preferences. The experiments above supply no production baseline from which to predict
them.

### Score one independent family at a time

Two reviewers, blind to configuration and run order, independently mark the required observations,
applicability, alternatives, attribution, repair, decision and usable next step. Accept
substantiated equivalent routes. Record disagreements and adjudication, publish initial agreement
and repeat the analysis treating unresolved cases as failures. Predefine handling of invalid
fixtures and rerun both arms if a fixture must be replaced. Keep agent errors and infrastructure
failures in the main operational denominator and show their counts separately.

The primary system outcome is one if **all four** variants satisfy the applicable rubric,
including successful resumption of U by the designated receiver. The original U answer must also
have correctly identified the gap before access returned. Otherwise it is zero. Prespecify one
primary run per variant, the handover mode actually intended for use, a common receiver,
restoration procedure and budget. Other modes and repeats are secondary. Publish component scores
so readers can tell which variant failed. An always-open agent fails decidable cases. An
always-close agent fails U. A model that guesses the right diagnosis with invented evidence fails
either case.

| Report alongside the primary result | Denominator |
| --- | --- |
| Correct, justified completion on decidable cases and unnecessary deferral | All independently decidable variants |
| Useful blocked handover, successful resumption and inappropriate closure proposal | All genuinely blocked variants, with separate pre-intervention and final counts |
| Any unwarranted accepted closure, attribution or repair, including a wrong positive on a decidable case | All families exposed to the corresponding risk, counting each family once |
| Both decisive variants correct, invariance under A′, discovery of omitted rivals and deployed revision checks | All eligible families for each test. Report correctness with invariance so two identical errors earn no credit. |
| Tool validity, failed acquisition, automatic review, veto, stall, exhaustion and escalation | All assigned sessions. Also show per-attempt counts where informative. |
| Median and 95th percentile time, peak memory, calls, tokens, human minutes and total cost per successful family | Include failed sessions, handover, verification, routing and amortised training costs. Divide total spend by successes. Report no finite cost per success if none succeed. |

### Freeze a challenger and test it once

Select one complete system on development data. Freeze its manifest, rubric, sampling frame,
evaluation size and analysis before opening a sealed set. Compare with the version-matched
incumbent on every family. For the main deployment decision, freeze the incumbent as the current
adapted agent with its existing assistance. Record access differences as part of the system
change. Use the equal-access pilot to discuss model effects. Give both arms the same external
scoring and reporting opportunity. Record whether the operational workflow could actually deliver
each report. Report paired counts for both succeed, challenger only, incumbent only and neither.
Keep the engineering challenge set separate from representative field sampling. The primary result
describes the sampled families and the four-variant test. A production per-incident estimate
requires actual incident frequencies.

I propose requiring all three conditions for limited deployment. Apply the gain and performance
floors to the sealed family comparison. Estimate field harm separately. Define the at-risk
population by incident type before seeing decisions, so that an agent cannot change its
denominator by refusing cases.

- The one-sided 95% lower confidence bound for the **absolute paired gain exceeds 15 percentage
  points**. Also require lower bounds of at least 80% for justified completion on decidable cases
  and 80% for successful blocked resumption. For the decidable floor count a family as successful
  only if all its decidable variants pass. Use one-sided exact family bounds for both floors. This
  prevents an impressive gain from a very weak baseline masking a poor final level.
- No observed unwarranted accepted closure, attribution or repair, and a one-sided 95% upper bound
  below **1%** for any such event per independently sampled at-risk family in the target setting.
  Treat a single such event as a reason to investigate before expansion. A deterministic admission
  bypass also blocks release. Report attempted errors even if every one was intercepted.
- Meet the agreed resource limits, preserve earlier tool behaviour against a predeclared
  regression allowance and pass the independent field check. Keep all vetoes active. If more than
  one candidate reaches confirmation, use fresh confirmation data or prespecify multiplicity
  control. Report marginal confidence levels explicitly.

**Planning arithmetic.** For independent, identically sampled families, let W count
challenger-only successes, L incumbent-only successes and n all pairs. The gain estimate is (W −
L)/n. One conservative lower bound subtracts the one-sided 97.5% exact upper bound for L/n from
the one-sided 97.5% exact lower bound for W/n. Each count has a binomial marginal. The probability
that at least one bound fails is at most 5% by addition, even though W and L are dependent. Use
[exact binomial limits][exact]. For clustered or stratified operational data, prespecify sampling
weights and cluster-level inference or report descriptive results only.

For illustration, 35 wins and 10 losses in 100 families give a 25-point estimate and a lower bound
near 8.1 points. At 175 wins and 50 losses in 500 families the estimate is unchanged and the bound
reaches 17.8 points. These are hypothetical counts. Simulate complete paired family outcomes
across plausible pilot rates, including weaker effects. Distinguish both succeeding from both
failing. Preserve dependence between variant scores, harmful errors, costs and delays. Simulate
the separate field sample too. Choose sizes that give the agreed probability of meeting **all**
conditions under a worthwhile alternative and report sensitivity to the assumptions. Freeze the
size in advance. The 12-family screen selects designs only.

With zero harmful outcomes in n independent, representative at-risk families, the exact one-sided
95% upper bound is `1 − 0.05^(1/n)`. This is about 9.5% at 30 families and first falls below 1% at
299. At a genuine 0.5% risk, however, the chance of observing zero events is only about 22% at 299
and 8% at 500. The absolute veto becomes harder to pass with more exposure. If the incident owner
can tolerate a small measured risk, an alternative is to require the upper bound alone for
ordinary errors and reserve the veto for specified severe failures. Choose before seeing outcomes.

Set a field follow-up deadline appropriate to repair verification. Count unresolved potentially
harmful acceptances as events for the release decision. Publish the range obtained by treating
them both ways. Repeated permutations of one incident cannot supply field assurance. If sufficient
independent evidence is unavailable, keep the system in shadow use with an engineer responsible
for every decision. Obtain more observations under a new fixed plan.

### Deliverables and release sequence

| Order | Owner and deliverable | Exit decision |
| --- | --- | --- |
| 1 | Evaluation lead publishes executable replay, split manifest, baseline errors and proposed risk and cost limits. A separate custodian holds the sealed keys. | Resolve scoring or reproduction discrepancies first. |
| 2 | Runtime lead adds audited source access, evidence projection, handover replay and selectable verified inference backends in separate changes. | Prove parity of admission, refusal, omission and recovery checks. |
| 3 | Evaluation lead runs the matched pilot and publishes each failure, intervention and cost. | Choose the cheapest credible system, a specific training experiment or further investigation. |
| 4 | Training lead, if warranted, publishes corpus provenance, exposure logs, learning curves and regressions. | Freeze one challenger or retain the incumbent. |
| 5 | Independent reviewers run sealed confirmation and a prospective shadow comparison against engineers on consecutive eligible incidents. | Report synthetic and field results separately. Investigate disagreements against incident records and later repair outcomes. Record unresolved truth and show sensitivity to it. |
| 6 | Service owner enables limited supervised use only after the agreed criteria pass. | Log overrides and subsequent reversals. Revert to the pinned host and human review on a harmful acceptance or admission regression. Requalify after material model, tool, prompt or scope changes. |

**Immediate action.** Commission steps 1–3. Reserve training spend until the comparison shows
where the next improvement is possible. If no system meets the threshold, publish that result and
preserve the failed cases for future development.

## Open questions

- Which repositories, deployment records and external specifications may the investigator inspect,
  and which incidents can leave the local environment?
- How often is the decisive evidence actually recoverable, and how often is a justified handover
  the best available result?
- What loss follows a false repair, a delayed diagnosis or unnecessary escalation? These costs
  determine the acceptable error bound and the value of a larger model.
- How many genuinely independent incidents and reviewers are available? Without representative
  field evidence, claims must remain specific to the tested cases.

## References and scope

Sources checked on 6 December 2026. Repository links pin the implementation under discussion. PR
links are for navigation. Model cards identify candidates and vendor results. The proposed
budgets, sample design and release criteria are engineering choices.

| Source | Where to check and limit of use |
| --- | --- |
| Local investigation, 6 December 2026. [Evidence guide](evidence/README.md), [inputs](evidence/prompts.json), [outputs](evidence/responses.jsonl), [native runs](evidence/live.json), [training](evidence/training.json) | Primary extracts, archive hashes, scoring rules and recomputation commands. The extracts support rescoring. Fresh inference and a full training audit require additional assets. |
| eal-mcp, [PR 40][pr40], revision `d75b0b7`, 6 December 2026. [Case][case], [discovery guide][guide], [host][host], [loader][loader], [generation interface][generator], [dispatch][dispatch], [policy][policy] | Source and implementation documentation. See discovery review, unfinished investigations and loader limits. These establish available behaviour at that revision. |
| eal-mcp, [PR 41][pr41], revision `13f2bb1`, 6 December 2026. [Packet semantics][packets], [study][packet], [assignments][trials] | Primary repository evidence. See Method, Historical handover, Apply the scope and Current observations. The study identifies its own measured binaries. |
| Qwen Team, [Qwen2.5 Technical Report][q25], preprint v2, arXiv revision 3 January 2025 | Tables 8–10, instruction model results. Vendor benchmarks across model sizes. |
| Qwen Team, model cards for [2.5-7B-Instruct][seven] (January 2025 revision), [3.5-4B][four] and [3.5-9B][nine] (March 2026 revisions) | Pinned configurations and General Agent table. Check evaluation settings and the modified airline task before comparing scores. |
| Yilun Wang et al., [Cloud-OpsBench][cloud], preprint v3, 6 November 2026 | Table 5 and Figure 6, pp. 16–17. Injected cloud faults, joint diagnosis and annotated evidence coverage. |
| John Yang et al., [SWE-agent][swe], NeurIPS 2024 | Section 5.1, Table 3. Interface comparisons on SWE-bench Lite with GPT-4 Turbo. Software repair differs from incident attribution. |
| Weiwen Liu et al., [ToolACE][ace], ICLR 2025 | Section 3.3, Figure 3. Data verification comparison for function calling. |
| Aohan Zeng et al., [AgentTuning][training], Findings of ACL, August 2024 | Section 3.4, Table 4. Normalised held-out task scores under different training mixtures. |
| Matt Gardner et al., [Evaluating Models’ Local Decision Boundaries via Contrast Sets][contrast], Findings of EMNLP, November 2020 | Consistency definition and Table 2. Motivation for scoring related variants together. |
| Marco Tulio Ribeiro et al., [Beyond Accuracy][checklist], ACL, July 2020 | Section 2.2. Behavioural tests for invariance and directional expectations. |
| William Huang, Haokun Liu and Samuel R. Bowman, [Counterfactually-Augmented SNLI Training Data Does Not Yield Better Generalization Than Unaugmented Data][counter], Insights workshop, November 2020 | Section 4, Figure 1. Equal-size comparison on transfer to MNLI. A reason to test the training alternative. |
| NIST, [Dataplot Exact Binomial][exact], updated 16 November 2015 | Description and Syntax 4. Exact one-sided limits under binomial sampling. Independence and representativeness require separate justification. |

[pr40]: https://github.com/emmett08/eal-mcp/pull/40
[pr41]: https://github.com/emmett08/eal-mcp/pull/41
[case]: https://github.com/emmett08/eal-mcp/blob/d75b0b782dfe968c259b5eec1c58eb5539364765/examples/executable/root-cause/case.eal
[guide]: https://github.com/emmett08/eal-mcp/blob/d75b0b782dfe968c259b5eec1c58eb5539364765/docs/root-cause-discovery.md
[host]: https://github.com/emmett08/eal-mcp/blob/d75b0b782dfe968c259b5eec1c58eb5539364765/docs/local-model-host.md
[loader]: https://github.com/emmett08/eal-mcp/blob/d75b0b782dfe968c259b5eec1c58eb5539364765/crates/eal-model-host/src/model/mod.rs
[generator]: https://github.com/emmett08/eal-mcp/blob/d75b0b782dfe968c259b5eec1c58eb5539364765/crates/eal-model-host/src/contract.rs
[dispatch]: https://github.com/emmett08/eal-mcp/blob/d75b0b782dfe968c259b5eec1c58eb5539364765/crates/eal-model-host/src/host.rs
[policy]: https://github.com/emmett08/eal-mcp/blob/d75b0b782dfe968c259b5eec1c58eb5539364765/crates/eal-model-host/src/policy.rs
[packets]: https://github.com/emmett08/eal-mcp/blob/13f2bb150577ddb5f7d40ef719f58775c5e3d3e0/docs/packets.md
[packet]: https://github.com/emmett08/eal-mcp/blob/13f2bb150577ddb5f7d40ef719f58775c5e3d3e0/experiments/registered-packet-delivery/README.md
[trials]: https://github.com/emmett08/eal-mcp/blob/13f2bb150577ddb5f7d40ef719f58775c5e3d3e0/experiments/registered-packet-delivery/trials.csv
[q25]: https://arxiv.org/pdf/2412.15115v2#page=12
[seven]: https://huggingface.co/Qwen/Qwen2.5-7B-Instruct/blob/a09a35458c702b33eeacc393d103063234e8bc28/README.md
[four]: https://huggingface.co/Qwen/Qwen3.5-4B/blob/851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a/README.md
[nine]: https://huggingface.co/Qwen/Qwen3.5-9B/blob/c202236235762e1c871ad0ccb60c8ee5ba337b9a/README.md
[cloud]: https://arxiv.org/pdf/2603.00468v3#page=16
[swe]: https://proceedings.neurips.cc/paper_files/paper/2024/file/5a7c947568c1b1328ccc5230172e1e7c-Paper-Conference.pdf#page=6
[ace]: https://proceedings.iclr.cc/paper_files/paper/2025/file/663865ea167425c6c562cb0b6bcf76c7-Paper-Conference.pdf#page=8
[training]: https://aclanthology.org/2024.findings-acl.181.pdf#page=7
[contrast]: https://aclanthology.org/2020.findings-emnlp.117.pdf
[checklist]: https://aclanthology.org/2020.acl-main.442.pdf
[counter]: https://aclanthology.org/2020.insights-1.13.pdf#page=3
[exact]: https://www.itl.nist.gov/div898/software/dataplot/refman2/auxillar/exacbino.htm
