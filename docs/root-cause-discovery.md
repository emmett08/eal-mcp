# What evidence would change the diagnosis?

A scheduler set a retry delay of 1,500 seconds. A replay shows that the
client can produce that delay by reading milliseconds as seconds. The scheduler can also select a
configured delay and ignore the decoded value. Fixing the decoder would leave that
second path unchanged. The next useful observation is the scheduler's choice
for the failed request.

The [runnable EAL/4 case](../examples/executable/root-cause/) lets an agent
make this distinction. It separates a candidate mechanism (`diagnosis`),
its contribution to this incident (`attribution`) and the effect of a specific
change (`repair`). Each claim has its own evidence requirements.

## Discover what the first explanation leaves implicit

Start with the symptom, the affected requests, the time interval and a
comparison in which the symptom is absent. Trace the value or event backwards
through the deployed system. At each boundary ask who produced it, who could
change or bypass it, and which observation identifies the path actually taken.
A deployment manifest, a dependency lock file and a request trace can reveal
different parts of that path. Follow a dependency into another repository when
its behaviour could change the diagnosis or the choice of repair.

For each inference, finish the sentence “These observations support this
claim provided that …”. Change one of the resulting conditions while keeping
the observations fixed. If the conclusion changes, the condition needs a test
or an explicit qualification. For example, the replay result survives a switch
to the configured delay. The attribution to the decoder does not.

| Question | EAL/4 representation | What to inspect |
| --- | --- | --- |
| Which system produced the symptom? | `environment`, `evidence`, `require`, `max_age` | Incident identity, deployed artefacts, configuration, original observation time and comparison interval |
| Does the upstream behaviour apply here? | `assumption` with `validate`, optionally `valid_from` and `valid_until` | Match the deployed build to the revision inspected. Check flags, generated code and local patches where relevant. |
| Why does the observation favour this mechanism? | `reasoning` with `rationale` and evidence in `backing` | Read the producer's implementation, versioned specification and relevant change history. Check conflicts against observed behaviour. |
| What else predicts the symptom? | A separate `claim` and `argument` for each material rival, with an `objection` where it changes an inference | Write predictions before inspecting the discriminating result. Allow simultaneous causes. Include a measurement fault where plausible. |
| What must be true before attributing the incident? | Positive `evidence` or `premises` on the attribution argument | Check the actual incident path. Use `bind` to carry an observed identity between requests, or `derive` to test a retained value. |
| What would the repair change? | A further claim with its own argument | Reproduce the failure before the change, replay after it and check a case the change must preserve. State the remaining scope of uncertainty. |

Keep the source location, revision, query, coverage and finding for each
external check. A specification establishes intended behaviour. The deployed
code and incident observations establish what could execute and what did
execute. When they disagree, preserve both findings and investigate the
difference. A failed search needs its search bounds and access limitations.
An empty trace is evidence of absence only if the relevant path would have
produced a retained, identifiable event.

An objection can challenge a conclusion (`-x> claim`), the applicability of a
premise (`-x> assumption`), the warrant (`-x> reasoning`) or one application of
that warrant (`-x> argument`). Evidence can also defeat an objection. The
example targets the replay inference because the replay can be accurate even
when the scheduler bypassed the decoder.

## Make a missing check visible

One accepted argument can support a claim. A missing observation can leave
an objection inactive. Together these rules explain how an agent can see
`supported` and a complete computation before it has tested a rival.

Put indispensable checks on **every route to the stronger claim**. In the
example, `wire_path` checks the selected path, input, unit, scale and result.
A second scaling operation could produce the same delay with the correct unit.
It reads the observation behind `override`, which can be usable even when its
predicate evaluates to false. An agent using only the existing grammar can
already withhold attribution this way. Keep applicability checks separate from
the rival prediction. Otherwise a wrong build and a false prediction can both
make a conjunction fail.

The host also needs a reference independent of the argument under review.
Derive a minimum list of evidence IDs from the incident scope, dependency
inventory and rival predictions. Retain the reasons for including or excluding
each source. Revisit the list when a new path appears. Copying the output of
`eal_plan` into this list would hide anything the author forgot to declare.
A separate reviewer can challenge the list. Where the review itself matters,
a [scoped review](executable-programs.md) can supply evidence against a named
criterion and scope. When attribution depends on a reviewer ruling out a
rival, require a positive finding that the reviewer rejected that rival.
An inactive objection alone leaves the reason for its inactivity ambiguous.

## Give the agent a repeatable investigation

The following instruction can accompany an EAL file and the host's list.

> State the narrowest claim the current observations support. Trace its
> dependencies to the deployed revisions. For each material assumption,
> identify an observation that could show it is wrong. Construct the strongest
> competing explanation consistent with the observations. Include a joint
> explanation if both mechanisms could contribute. State where their predictions
> differ and obtain that evidence first. Extend the EAL source when a new
> dependency or challenge appears. Compare the plan with the independent list,
> collect, assess and review again. Pursue feasible checks that could
> change the diagnosis or the choice of repair.
> If access or budget prevents a decisive check, name the unresolved alternatives,
> the missing observation and how to obtain it. Report the evidence for the
> proposed repair separately.

1. Call `eal_validate` and `eal_plan` for the intended claim. Inspect each
   argument, its assumptions, backing and objections. An empty group prompts a
   question about the inference. Counting declarations cannot answer it.
2. Use authorised tools to research the missing context. Bind observations
   through the operator's [manifest](direct-tools.md). Run `eal_execute`, or use
   `eal_collect` followed by `eal_reason` for partial evidence.
3. Call the operator tool `eal_review_discovery` with the exact source, claim,
   retained assessment ID and independent minimum. The [example commands](../examples/executable/root-cause/README.md)
   use the equivalent text host operation `review_discovery`.
4. Use [revision advice](revision-advice.md) to check whether an alternative
   route can support the claim without a necessary result. Verify proposed
   changes against the incident and a case where the answer should differ.
5. Follow the report back to the evidence, amend the argument or acquire the
   missing observations, and reassess. Reopen the question when revisions,
   configuration, observation age or contrary evidence change its basis.

### Interpret the review

`EAL/discovery-review/1` checks the assessed source including imports and the
installed method identity. It reads the full stored assessment at `assessed_at`.
It reads the corresponding collection without contacting any tool. Match
`collection_id`, `assessment_id`, source and context digests, method registry,
assessment time, claim and required checks to the current investigation.
Reading an older result must leave the latest collection unchanged.
An invalid assessment or mismatched revision cannot supply a review. Registered
clients retain their existing restricted tools. An operator can review the
stored assessment in the same workspace.

| Result | Next action |
| --- | --- |
| `undeclared_evidence` | Add the missing declaration or document why the independent requirement changed. |
| `disconnected_evidence` | The declaration exists outside the claim's dependencies. Check its intended role. A successful unrelated test cannot discharge it. |
| `unresolved_evidence` | Inspect `availability_issues`. Follow `depends_on` to missing parents, resolve access or scope, refresh stale observations or repair an undecidable predicate. |
| `missing_provenance` | A required ID in the plan lacks a matching tool observation. Obtain the observation. For a derived test, name the measured inputs in the independent list. |
| `unresolved_methods` | Inspect the named arguments. A rival may lack support because its method could not evaluate the supplied inputs. Correct the inputs, binding or verification and reassess. |
| `inconclusive_reviews` | A scoped reviewer could not settle the question. Read the reasons, obtain the missing information and request a new review. This gap remains even when a predicate on the verdict evaluates to true. |
| `requirements: not_met` | At least one comparable predicate failed and all were decidable. Inspect which one in `eal_explain`. A failed positive requirement and a failed rival prediction have different implications. |
| `requirements: met` | The declared evidence predicates held. Check that the source, measurement and inference answer the intended question. |

For example, require `override` in the independent list. Its tool supplies the
incident trace. The argument can separately require the calculation
`wire_path` to succeed. A constant calculation can satisfy its own predicate
without inspecting any repository. It cannot discharge a required observation.
This rule applies to the discovery review. Ordinary EAL calculations retain
their existing semantics.

The `provenance` entry identifies the matched tool run, version, binding,
input and returned data by ID or digest. It includes the retained measurement
time and the original run ID on reuse. A stale measurement can have provenance
and still leave a gap. Compare the configured tool and request with the
expected repository, deployed revision and path. Require the returned identity
where available. A file fixture and a live repository query can both yield a
receipt. The operator must establish which one the investigation needs.

For each evidence declaration, `check_fields` names the paths tested by
direct comparisons. Read the EAL source for the operators, expected values
and any further predicates counted in `other_predicate_count`. For example,
the T17 trace must distinguish a configured delay from the decoded value.
If the scheduler selected the decoded value, inspect the input, unit, scale
and result to distinguish a unit error from additional scaling.

For example, a trial count can fall below a required threshold. That comparison
has a definite result. If the count is missing, the method cannot make the
comparison. Both cases can leave a rival unsupported. Inspect the argument's
`method_issue`, the binding and the full explanation before excluding it.
A failed prerequisite can also make a method unnecessary on that route.
Older assessments recorded only whether a method predicate held. Reassess
a false result if the review cannot tell whether the comparison was possible.

The independent list can only add gaps. The planner always follows all declared
routes, assumptions, backing, objections, defences and bound inputs for the claim.
A strict review can therefore request evidence on a route the engineer considers
irrelevant. Explain and narrow the claim if that route lies outside the question.
Check each route that could independently support the claim. A required
observation on one route can be absent from another. Test this by withdrawing
the observation and checking whether the stronger claim still has support.

### Decide when to stop

Keep three results separate. `assessment_complete` concerns computation.
`evidence_coverage: covered` means all six gap lists are empty, including when
a test contradicts the proposed explanation. `claim_status` describes support
under the authored argument. None certifies an exhaustive search.

For automated use, have the **host** retain the reviewed source digest, scope,
minimum checks and intended claim. The host should call the review itself and
withhold a definitive answer on an error, a mismatched identity, incomplete
computation, open coverage or lack of support for that exact claim. Check the
expected direction of decisive tests, assumption intervals and unresolved
challenges. A model can otherwise skip an optional call, weaken a predicate or
substitute an easier claim. The [local model host](local-model-host.md#require-discovery-review-before-accepting-finish)
can enforce the review with `requires_discovery_review`. The example shows a
further check for reporting a supported repair. Other MCP clients need to
enforce their own stopping rule.

Stop with a bounded attribution when the evidence distinguishes the mechanism
from the remaining material rivals for the stated incident. If a feasible
observation could still change that conclusion or the repair, pursue it. When
available tests cannot discriminate, report the surviving explanations or their
shared consequence. A reversible mitigation may be justified while the cause
remains open. A repair recommendation needs its own evidence.

### Hand over an open question

The [local host handover](local-model-host.md#resume-an-unfinished-investigation)
records why discovery stopped and what another investigator can check.
When a current review is available, `run.handoff.findings` follows gaps
through dependencies, including objections. An affected claim may retain
support through another argument. Inspect its status and the affected
route before deciding what the gap changes. In T17 a missing trace leaves
the configured-delay objection inactive. The replay can still support the
decoder error as a candidate while attribution and repair remain open.

Check the host's suggestions and any separate model account against the
original observations. Look again for missing upstream dependencies,
assumptions and rivals. The host can trace only the relationships declared
in the argument. Record new ones and revise the independent checks before
resuming. Preserve the earlier trace so the next investigator can identify
which observation or change in the argument altered the conclusion.

### Evaluate the stopping rule

To measure the effect on agents, hold cases, evidence access and budgets fixed.
Compare prose, the same obligations in EAL, and EAL with a host that requires
review. Include cases with withheld evidence and cases where the first guess
is correct. Score premature attribution, incorrect repairs, justified abstention,
unnecessary investigation and cost separately. The executable example tests
the distinction between outcomes. Agent behaviour requires this further study.
