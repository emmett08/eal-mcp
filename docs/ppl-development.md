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
