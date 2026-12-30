# Follow an investigation across chapters

A reader who finds a rate shared by three instruments has taken one step
towards choosing a command that works on every board with a given scan.
What if the reader knows how to compute an intersection but cannot explain
why one scan calls for one response? A list of visited definitions cannot
answer that question. Specify the capability, how to elicit it and what
evidence would justify an inference about the reader's performance.

The optional inquiry declaration in a PPL/1 manuscript relates three records.

* **Engineering inquiry.** For each question identify its disposition, scope,
  evidential basis, findings and subsequent uses in other chapters.
* **Instruction.** Specify alternative sets of teaching events. Before each
  reliance the reader must have encountered one complete set whose support
  is still available.
* **Assessment.** Explain what the reader should produce on a transfer task
  and why that would warrant a stated, qualified inference.

## Run the example

From the repository root run

```sh
sh tools/ppl.sh synthesise examples/ppl/investigation.ppl --requirements examples/ppl/investigation.requirements.json
```

This [manuscript](../examples/ppl/investigation.ppl) uses the two existing
controller chapters. The [inquiry](../examples/ppl/inquiry.json) has
three questions. It assesses two capabilities using two transfer tasks.
The earlier selection capability must also be available at
`Board.checklist`. The report records three checks and two capabilities.
The [contract](../examples/ppl/investigation.requirements.json) pins the
approved record independently of the chapter contracts.

The declaration comes before the first chapter. It names only the lowercase
SHA-256 of the inquiry file's exact bytes. The same digest and a path
relative to the operator's root belong to the manuscript requirements under
`inquiry`. Review the record, compare `sha256sum` with both pins, then
compute the canonical manuscript contract digest with `sh tools/ppl.sh digest`.
A mismatch fails verification. Omitting either half of the declaration also
fails. The original form without either half remains valid. The word
`inquiry` remains available in identifier positions.

## Follow a question

Supply exactly three root members. Use `"format": "PPL-inquiry/1"`, a
`questions` object and a `capabilities` object. Every event reference below
names a chapter and an event in that chapter, separated by a full stop.

Use one entry per chapter question, keyed by the qualified question ID.
Each entry requires all six members.

| Member | Interpretation |
| --- | --- |
| `disposition` | Exactly the chapter contract's current answer, limit or exercise, qualified by chapter. |
| `scope` | Nonempty statement of the circumstances in which this finding or open question applies. |
| `basis` | `deduction`, `stipulation`, `simulation`, `measurement`, `mixed` or `open`. |
| `status` | `answered`, `conditional`, `partial`, `deferred`, `underdetermined`, `refuted`, `reopened` or `open`. |
| `findings` | Distinct compulsory findings in the disposition's direct prerequisites. Include the designated finding of an answer. A limit may have no findings. |
| `handoffs` | Zero or more links to later chapters. A deferred question needs at least one. |

An `answered` question requires an answer and a basis other than `open`.
Use `refuted` for a proposed answer that has been defeated. Keep the
candidate proposition and counterexample in the chapter. These fields
represent a current assessment. Keep the history of earlier cases and
withdrawals in `compare` and `revise` events. A local answer may establish
a conditional theorem while application to a physical installation remains
an open question. Give that issue its own disposition if it affects the
decision. A proposed control supplies no evidence of improved human
performance.

Each handoff has the following four members. For example, to carry the
selection method from the first chapter into a revised board lesson, add
this entry to the `Primer.rate` handoffs.

```json
{
  "from": "Primer.choice",
  "to": "Board.checklist",
  "scope": "The three declared device lists",
  "purpose": "Ask which restrictions have to hold together on each board."
}
```

The source must be the disposition, a specified finding or a
`handoff`, `derive` or `limit` in its own chapter. It must remain
active at chapter exit. Both endpoints must be compulsory. Each pair is
unique within the question. The target must belong to a later chapter.
Its text must contain the precise qualified source ID and the original
scope string. For this example a possible addition is “Primer.choice used
this scope. The three declared device lists had to admit a common rate.
Which restrictions must hold together on the boards?” Recheck the revised
text and its evidence before updating the chapter pins. Adding only the
link above to the existing example fails.

A local `handoff` and `receive` pair connects units within one chapter.
A manuscript handoff preserves the question across chapters. It grants
no permission to treat a conditional result as general knowledge. Use
`supply` for a required earlier definition, proof or background. A later
decision needs its own grounds. Inspect the target's actual use of the
finding independently. An ID and a string cannot establish relevance.

## Require a capability before use

Key each capability by a unique PPL identifier. Give it the ten members
below. A capability may span several teaching events. Multiple capabilities
may use one assessment. For each chapter outcome, at least one capability
must name its transfer event and repeat its `ability` exactly.

| Member | Interpretation |
| --- | --- |
| `ability` | The performance the reader should be able to demonstrate. |
| `bundles` | Nonempty list of distinct, nonempty sets of supporting event IDs. Each inner array is a conjunction. The outer array permits alternatives. |
| `uses` | Distinct event IDs where the capability is already required. Use an empty array when the assessment is the only use. |
| `assessment` | The outcome's qualified transfer event. This is always an additional use unless already listed. |
| `grounds` | Observable features of a response to look for. |
| `warrant` | Why those observations support the claimed capability. |
| `backing` | The basis of that inference. |
| `qualifier` | Population, conditions or task family to which the inference extends. |
| `rival` | An alternative explanation of an apparently correct response. |
| `rebuttal` | A check that could distinguish the rival. It must differ from the rival. |

Permitted bundle members have role `apply`, `demonstrate`, `derive`,
`prove`, `evidence`, `mitigate`, `background`, `define`, `assume`,
`answer`, `procedure`, `recall` or `revise`. A bare statement cannot stand
in for its proof. An optional exercise cannot supply a premise.

For every use on each permitted path, there must be a complete bundle
strictly earlier on that path. A withdrawal expires all affected uses,
including indirect uses. An independent bundle can still support the
capability. The verifier first checks each chapter's prerequisites and
withdrawals with Python and Z3. Revisions are compulsory. The inquiry
checker then computes the live interval of each event and tests the
authored forward paths. Each shortcut eliminates the bundles whose
members it skips. At joins the checker retains separate sets of eliminated
bundles. This distinguishes two paths that each teach a complete
alternative from a path that teaches half of each. Every proposed
synthesised order is checked again, including orders with optional events
omitted. A failed replay identifies the capability and the unsupported
use. It does not prove there is no other possible order. Encode required
local ordering in the chapter's prerequisites.

The input limit is 2 MiB. One replay allows 1,000,000 support references
counting repetitions across uses. A shortcut check allows 262,144 units
per use, charging each relevant edge for the number of live alternatives
and path states considered there. Budget exhaustion gives an incomplete
result. No check accepts an exhausted search as proof.

## Interpret the evidence

The distinction between an assessment task and an argument from a response
to a claim follows [Mislevy, Almond and Lukas (2003)](https://www.ets.org/research/policy_research_reports/publications/report/2003/hsgs.html)
and [Mislevy (2006), section 2 and figure 3](https://files.eric.ed.gov/fulltext/ED518674.pdf#page=6).
Record unaided and assisted responses separately. Change the problem and
test again before extending the inference. The verifier checks the
declarations and the availability of instruction. The report leaves
semantic adequacy unassessed and reader learning unmeasured.

The [adverse cases](../tests/ppl/test_inquiry.py) change the designated
finding, move the consumer, remove a warrant, reuse a withdrawn result,
skip a required reminder and reverse a capability dependency on an
alternative schedule. They also compare the path algorithm against
explicit enumeration of all forward shortcut graphs on five events.

