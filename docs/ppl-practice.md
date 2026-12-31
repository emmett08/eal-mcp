# Applying mathematics and reviewing failure mechanisms

A controller has four possible commands. Two boards produce the same
reading. Three commands work on the first board and only the fourth
works on the second. The reader needs to know why the same reading
forces one output, how to test that output and what the test rules out.

The [board review](../examples/ppl/board.practice.json) traces those
steps in the [worked plan](../examples/ppl/board.ppl). The
[practice checker](../tools/ppl/practice.py) runs on an already resolved
chapter. It accepts a JSON object with exactly two members,
`applications` and `stages`. Each is an object keyed by local step ID.
Use an empty object when the chapter has no corresponding obligations.

## Trace a calculation to a decision

Give every `apply` step exactly one review. For the board the member
under `applications` has this form.

```json
{
  "verdict": {
    "inputs": {
      "duty": "Include NONE precisely when every placement fails.",
      "paired": "Group both rows by their shared amber scan because the controller has no other input."
    },
    "proof": "choice",
    "result": "CellChoice",
    "calculation": "The permitted sets {L, M, R} and {NONE} have empty intersection. CellChoice rules out a shared command.",
    "decision": "Obtain an observation separating these rows. A longer message generated solely from amber still gives one cell.",
    "check": "Test all four commands. The three placements fail on the second board and NONE fails on the first.",
    "limit": "This result covers two stipulated rows under a one-attempt rule."
  }
}
```

| Field | Review question |
| --- | --- |
| `inputs` | Which mathematical object does each premise supply, and why is the mapping justified? |
| `proof`, `result` | Which proved result licenses the calculation? |
| `calculation` | What follows after substitution, and by which operation? |
| `decision` | Which engineering action follows, and why? |
| `check` | How could someone independently challenge the result? |
| `limit` | Under what changes must the engineer reassess the decision? |

Each input key must match an actual bound premise. Include assumptions as
well as observations. The [language reference](ppl-reference.md) describes
the basis attached to each premise in the plan. Retain its evidential
status. A simulation can support conclusions about the simulated cases.

The proof ID must name an actual prerequisite of the application. Its
result must agree with both the application and the review. The checker
rejects omitted, invented and empty fields. A subject reviewer must still
check the mathematics and decide whether the stated evidence licenses the
mapping and action.

## Review the stages that matter here

Include every `problem`, `derive`, `demonstrate`, `revise`, `transfer`,
`evidence`, `procedure`, `apply` and `challenge` step. Also include each
event bearing a `stage:` anchor. Add any other material event by
its step ID. Use a `stage:` anchor to make that obligation discoverable
from the outline. Stage selection may differ between chapters.

Assess three categories separately for each stage. Use `bias` for a
human mechanism, `failure` for an AI failure mode and `interaction`
for a failure arising when people or models influence one another.
Every category requires a linked assessment or a reason for exclusion.
For example, a stipulated rule may require no model to draft it.

On a `challenge` with `fallacy:`, add a `fallacy` assessment for the
inference test. An `interacts:` link requires the `interaction` assessment.
If a `risk:` has none of these classifications and carries no bias, failure
or interaction code, add a `risk` assessment for that local description.
Link each applicable category to the challenge and its control. See the
[occurrence and assessment rules](ppl-risks.md).

```json
{
  "duty": {
    "bias": {
      "challenge": "habit",
      "mitigation": "design",
      "why": "A reviewer expecting L to work might overlook when the report is compulsory."
    },
    "failure": {
      "excluded": "The exercise supplies the fixed requirement directly. No assistant drafts it."
    },
    "interaction": {
      "excluded": "Readers see the fixed rule before discussing test selection with an assistant."
    }
  }
}
```

The challenge provides the actors, possible mechanism, rival explanation
and distinguishing test. The linked mitigation must address that challenge
and specify the control, justification, cost and residual risk. Explain in
`why` how the mechanism could affect this particular stage. A review may
refer to a later discussion of the hazard. This annotation adds no
prerequisite to the reader's route.

Every challenge must be reviewed at its own step. When the challenge has
mechanism anchors, use it only for those categories and retain each of
them in its own assessment. A reason for exclusion cannot override such
an anchor. Each `mitigation:` anchor requires a reviewed control. Each
`residual:` anchor must belong to a reviewed control or a limitation that
depends on one through live prerequisites.

The worked review covers one application and ten stages. Twenty-six
assessments cite the proposed control. Four explain exclusions. These
counts measure the coverage of the review. To test the proposed
human–AI interaction, vary the prompt while holding the available board
rows fixed. Record which rows the tests cover. To evaluate the mitigation,
compare coverage and cost with and without the independent check.
