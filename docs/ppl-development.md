# Why the next mathematical step is needed

A manuscript may add a `development` file pin to its requirements. The
manuscript fingerprint binds that pin. PPL/1 manuscript syntax and ordinary
plans remain compatible. Supply a JSON object with format `PPL-development/1`
and a `chapters` object with one entry per declared chapter.

## One chapter

The first event is the problem. The entry below uses local event names.
The short example assumes one proof, one additional term, no controls and
no concealed trial. The ordinary practice checks still apply.

```json
{
  "attempt": "draw",
  "gap": "ambiguity",
  "question": "choose",
  "application": "solve",
  "variation": "change",
  "transfer": "assess",
  "lessons": {
    "common": {"prompt": "need", "claim": "eto:board.C2", "kind": "warrant"}
  },
  "introductions": {"summary": "need"},
  "controls": {},
  "disclosures": []
}
```

Give a concrete first task and show where a plausible judgement leaves
the decision unresolved. Store these as distinct compulsory recalls with
exact text in the teaching brief. The problem, attempt, gap and motivating
question must be in the introductory units, in that order. Return to an
application, change the case with an application, demonstration, derivation
or revision, and set a separate transfer task.

Key `lessons` by every local proof event. A prompt is a compulsory
brief-backed recall before the corresponding statement. Several results
can address one difficulty. Both the prompt and proof cite the claim.
The proof cites the EJL justification applied to that claim. Classify the
relationship as `warrant`, `support`, `boundary` or `background`.
A link to background does not promote it to a premise. Use
`introductions` to place a specific motivation before an additional
definition, item of background or assumption. [Proof imports](ppl-proof-links.md)
separately check which result is available to the argument.

Bind each mitigation event to a record with the challenge ID and digest
from `development.control_record`. Review the mechanism, rival, discriminator,
actors, status, local anchors, sources, control, justification, cost and
residual together. Recompute the binding only after reassessment.

For a concealed investigation, add a disclosure item such as

```json
{"trial":"firstTry","finding":"sites","hint":"bridge","revision":"enlarge",
 "conceal":["unintended bridge"]}
```

Give an unaided prompt, derive a finding, introduce the named mechanism,
then revise the assumptions using both the finding and the proposed
mechanism. Text matching ignores case and repeated whitespace. Inspect
the separate rendered edition and any agent context for answers in other
words, artwork, examples or headings.

## What the check establishes

Presentation edges are separate from proof premises. The chapter checker
validates authored order and shortcuts. The manuscript scheduler includes
these edges in its optimisation and rechecks the returned sequence.
For a theory-first route, the pivot applies to mathematics before the
specified application. A later problem can require that application's answer.
The development report includes the edges and argument locations so a
publisher can check actual reading order.

Removing a required prompt, reusing a different claim, detaching a control
or disclosing a listed answer early is a structural failure. Reviewers still
judge whether the problem motivates the result, the changed case is material,
and the proof and its use are sound. Test learning and unaided discovery on
fresh cases.

## Requiring a comparison for every development

A manuscript that needs the stricter check selects `PPL-development/2`.
Keep the PPL/1 grammar, pins and fields above. Require this format in the
book's acceptance check to prevent an unintended return to the earlier
contract. The original `PPL-development/1` remains available for existing
plans. Both formats reject a bare “Try it” in the prompt or gap, even if
the teaching brief has the same wording.

In version 2 each chapter adds two maps, `difficulties` and `applications`.
Every definition has an `introductions` entry naming the earlier question
or compulsory recall that motivates it. The opening gap must precede that
question or recall. A distinct question about a second task can introduce
a separate group of terms. Inspect these groupings against the actual
reading order and split them where a concept has no purpose yet.

For each distinct prompt in `lessons`, write one pair of contrasting cases,
observations or limiting conditions in `difficulties`. State the capability
needed from each proof using that prompt. This example shows a single entry.

```json
{
  "need": {
    "first": "A reading of ten ohms can come from four and six.",
    "second": "The same total can come from three and seven.",
    "capabilities": {
      "common": "Find a current meeting the component limit in both cases."
    },
    "sha256": "<reviewed fingerprint>"
  }
}
```

Print the pair before asking the question. Check that the case leaves
something for the reader to decide. The verifier checks for missing cases,
duplicates after punctuation and case normalisation, uncovered proofs,
stale motivations, missing introduction links and listed disclosures
within the pair. The digest binds the attempt, gap, question, prompt,
comparison, capabilities and associated proofs. Compute it using
`development.motivation_version(chapter_record, by, prompt_id, pair)`
after reviewing that combination. Here `by` maps event IDs to parsed events.

For each `apply` event, review its argument, scope, premise origins and
status. Record `development.application_record(step, by, lesson)` under
its ID in `applications`. Pass its `lessons` entry for a local proof or
the matching `proof_imports` entry for an imported one. Recheck the
application after any change to the named premises, use or proof binding.
Version 2 requires [reviewed instantiations](ppl-proof-links.md#reviewed-instantiations)
for every direct mathematical import.

The verifier checks the declared dependencies and their order. It cannot
judge whether the cases actually demonstrate necessity, a capability is
worth teaching, or a new explanation is mathematically correct. Changing
an input pin alone does not renew the review. Recomputing a review digest
can preserve a mistake. Challenge the cases independently and inspect the
rendered text before acceptance.
