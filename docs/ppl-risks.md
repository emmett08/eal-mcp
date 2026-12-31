# Which error does this control address?

A meter reads 5 Ω. The leads may have touched the first resistor or a
fixture. A calculation that assumes contact with the resistor permits
1 A. If the leads touched the fixture, one compatible installation
dissipates 8 W in a resistor rated for 7 W. The [worked outline](../examples/ppl/risks/circuit.eto)
shows why 0.5 A meets the limit in every compatible case.

Two errors could affect this judgement. An assistant may omit the contact
condition. A second assistant may reuse the resulting incomplete list of
cases. Checking the lead positions addresses the first error. Reconstructing
the cases independently addresses the second.

Run the [plan](../examples/ppl/risks/circuit.ppl) from the repository root.

```sh
sh tools/ppl.sh check examples/ppl/risks/circuit.ppl \
  --requirements examples/ppl/risks/circuit.requirements.json --root . --details --z3
```

The trace identifies each source entry and the teaching step that uses it.
Z3 checks for a route that violates the specified prerequisites. Omit
`--z3` to run the structural checks alone.

## Name the occurrence at the inference

Place the anchors in the [final ETO reference group](development.md#trace-engineering-questions-and-risks).
The following entries illustrate the links in the example.

| Entry | Anchors | Interpretation |
| --- | --- | --- |
| A₁ | `risk:circuit.Contact`, `failure:F16.16`, `fallacy:RA096`, `assessment:circuit.ContactCheck` | Test whether the proposal treats contact as established. The conditional calculation remains valid. |
| UM₁ | `mitigation:M15`, `mitigates:circuit.Contact`, `residual:circuit.Subject`, `remains:circuit.Contact`, `assessment:circuit.ConnectionReview` | Check the connections. The original note may still leave the subject unidentified. |
| G₃ | `risk:circuit.Verification`, `failure:F23.12`, `interacts:circuit.Contact` | The verifier may inherit the omission. |
| W₂ | `mitigation:M08`, `mitigates:circuit.Verification`, `residual:circuit.Specification`, `remains:circuit.Verification` | Both reconstructions may start from an incomplete specification. |

An occurrence names a possible error at one entry. Several catalogue
codes can describe it. Give independently controlled errors separate
entries even when they share a code. An `interaction:` code classifies
a mechanism. Each `interacts:` identifies an earlier participant.

The [ETO resolver](../examples/eto/ETOReferences.java) and PPL source
reader apply the same rules within each outline.

- Declare at most one `risk:` per entry and use each name once. Every
  `interacts:`, `mitigates:` and `remains:` must refer to an earlier
  declaration in this outline. Each `interacts:` also needs a new
  occurrence on the current entry.
- Pair `mitigates:` with `mitigation:` and `remains:` with `residual:`.
  Each relation takes one target per entry. When an entry contains both
  a control and a residual and names a target, give both relations the
  same target. Existing entries without either relation remain valid.
- Attach `assessment:` to a declaration, fallacy test, named control or
  named residual. Separate a new declaration from a control or residual
  for an earlier occurrence if the entry needs an assessment.

## Trace the dependencies in PPL

Use the same topic for the ETO document, risk names and assessment names.
Copy each group of related anchors to a step citing the corresponding site.

1. Give each occurrence its own `challenge`. Keep its mechanism codes,
   fallacy tests and interaction links together. For an interaction, the
   new challenge must depend directly or indirectly on a control for each
   earlier participant. This orders the lesson without asserting causation.
2. On `mitigate`, require the challenge in `needs`, identify it in
   `challenge` and point `mitigates:` to its occurrence. Keep the control
   codes with this link.
3. Keep `remains:` with its residual on the control or on a `limit` that
   depends on a control for that occurrence. A `revise` step breaks the
   chain of inherited controls.
4. Keep assessments with the control if the entry has `mitigates:`,
   otherwise with the named residual if present, otherwise with the
   challenge. A [practice review](ppl-practice.md) tests stage coverage
   separately.

## Register tests and assessments

If an ETO contains `fallacy:` or `assessment:`, register one `review:topic`
in the [requirements](../examples/ppl/risks/circuit.requirements.json).
Use the standard [file and digest rules](ppl-reference.md#source-resolution).
The [review](../examples/ppl/risks/review.json) has three members.

| Member | Contents |
| --- | --- |
| `format` | `PPL-risk-review/1` |
| `fallacies` | Each distinct test code used in this outline, with its question or description. Use `RA` and three decimal digits. |
| `assessments` | Each assessment name without the topic, with one entry identifying its owner, basis and status. |

Both maps must match the references exactly. Either may be empty. A test
may recur. An assessment belongs to one site. Supply the ASCII label in
`site`, the qualified occurrence name in `risk`, an explanation in `basis`
and one `status`. For a fallacy test without a named occurrence use
`"risk": null`.

| Subject | Status without evidence file | Status requiring evidence |
| --- | --- | --- |
| Occurrence, test or residual alone | `open`, `hypothesis` | `observed`, `refuted` |
| Control with `mitigates:` | `open`, `proposed` | `evaluated` |

For the last column include an `evidence` object with a pinned `file`
(`path` and `sha256`) and a literal `marker` found exactly once in its
UTF-8 text. Keep the teaching challenge hypothetical even when the review
records an observation in a particular study.

The checker verifies the supplied inventory, identity, dependencies,
digests and locators. Reviewers must compare the inventory with the
intended catalogue revision, decide whether the inference fails and
read the cited evidence. An evaluated control may have had no effect.
