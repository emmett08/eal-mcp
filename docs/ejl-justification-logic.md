# Checking EJL reasons in Justification Logic

The [resistor example](../examples/ejl/resistor.ejl) gives two reasons for
accepting a resistance estimate. A decision uses that estimate to bound
the power. Which reasons still support the bound if the meter was on the
wrong part?

Run the six synthetic cases from the repository root with a JDK (17 or
later), `sha256sum` and `curl` for the first download of the pinned generator.

```sh
sh tools/evaluate-ejl.sh examples/ejl/resistor.ejl \
    examples/ejl/resistor.j0 examples/ejl/resistor.catalogue
```

The command prints tab-separated rows giving the EJL assertion, case,
query, formula and whether it holds. A false result is a successful
evaluation. Invalid input stops the command with a diagnostic and a
non-zero exit status.

## Formal interpretation

The [checker](../examples/ejl/J0Model.java) evaluates a specified modular
model of basic Justification Logic $J_0$ with an empty constant specification.
It uses the application and sum axioms and the modular interpretation in
[Artemov, Fitting and Studer, §§2.2 and 3.5](https://plato.stanford.edu/entries/logic-justification/).
Each case supplies a classical valuation of atoms and, independently, an
evidence function $E$ assigning a set of formulas to each term.

For a selected atomic term, $E$ contains exactly its declared formulas.
For an unselected term name it is empty. The checker uses the least sets
satisfying the two closure conditions.

$$
E(s+t)=E(s)\cup E(t)
$$

$$
E(s\cdot t)=\{G\mid \exists F\ ((F\to G)\in E(s)\land F\in E(t))\}.
$$

A justification assertion $t:F$ holds precisely when $F\in E(t)$.
Negation and implication have their classical truth conditions. Formula
matching is structural. Equal truth values do not make two formulas
interchangeable as evidence. Sum preserves alternatives without counting
repeated evidence twice. Application uses the implication on the left and
its exact antecedent on the right.

Each recursive call evaluates a proper subterm or subformula. Application
returns only consequents already present as subformulas of the given evidence.
Induction on terms therefore gives a finite set at each step. The same
induction shows that any evidence function satisfying the inclusions on
these inputs contains the computed sets. A missing formula in this least
model can still occur in a larger model. General validity requires a
separate argument.

## The resistor calculation

The [formal input](../examples/ejl/resistor.j0) assigns these meanings.

| Atom | Proposition |
| --- | --- |
| M | The meter has a current certificate and reports a value in the stated interval. |
| V | The [voltage and current bounds](ejl.md) hold for the installed part. |
| R | The installed part has resistance between 3.95 Ω and 4.05 Ω at 20 °C. |
| L | The part behaves ohmically at 20 °C with steady current of magnitude at most 1 A. |
| B | The part dissipates at most 4.05 W in this operating case. |

1. Given `transfer:(M -> R)` and `meter:M`, application yields
   `(transfer * meter):R`. The transfer warrant connects the report to
   the installed part.
2. Given `ratio:(V -> R)` and `load:V`, a second application yields
   `(ratio * load):R`. Let $r$ abbreviate the sum of those two terms.
3. Given `power:(R -> (L -> B))`, the first application yields
   $(\mathrm{power}\cdot r):(L\to B)$. With `limit:L` a second application
   yields $((\mathrm{power}\cdot r)\cdot\mathrm{limit}):B$.

The table distinguishes the supplied truth values of R and B from the
computed membership of R and B in the indicated evidence sets.

| Case | R true | Meter supports R | Second test supports R | B true | Power term supports B |
| --- | --- | --- | --- | --- | --- |
| BothTests | Yes | Yes | Yes | Yes | Yes |
| MeterChallenged | No | Yes | No | No | Yes |
| TransferWithdrawn | No | No | No | No | No |
| SecondTest | Yes | No | Yes | Yes | Yes |
| Overcurrent | Yes | Yes | Yes | No | No |
| ConflictingReports | No | Yes | No | No | Yes |

**MeterChallenged** is a countermodel to factivity. The meter argument
supports R while R is false. The case admits evidence against the warrant,
`spare:!transfer:(M -> R)`, alongside the warrant. The challenge leaves
the evidence set intact. **TransferWithdrawn** changes only the admitted
evidence by removing `transfer`. **SecondTest** shows how the alternative
route can suffice.

**Overcurrent** omits `limit`. Both reasons for R remain available, yet
the last application lacks its antecedent. The case stipulates that B is
false, as it would be at 2 A through 4 Ω. The failure of L alone cannot
establish that B is false.

**ConflictingReports** includes `expired:!M` against the ground and
`reference:!R` against the conclusion. The meter argument and the
counterevidence coexist. No rule converts support for B into permission
to act.

## Writing a model

The [grammar](../grammar/J0.g4) keeps formal assignments outside the EJL
prose. The [binding step](../examples/ejl/J0Evaluation.java) checks one
EJL document against a [catalogue](../examples/ejl/resistor.catalogue) with
one kind and key per line. The kinds are `DEFINITION`, `CLAIM`, `ARGUMENT`
and `SOURCE`. The example stipulates these entries.

- `evaluate` selects `Discipline.Proposition` or `Discipline.Concept.Distinction`.
  The optional `revision` pins the SHA-256 of the UTF-8 EJL source, including
  line breaks. The example uses this guard so a changed scope requires review.
- Bind the statement to an atom, each justification to a term and each
  reliance to a separate proposition and term. Follow EJL source order.
  Repeat the exact external reference or use `local` for inline text.
  A reliance always cites an EAL argument.
- Declare each `atom` once with its meaning in quotes. Each `evidence`
  assignment adds one formula to a term name. Term and atom names occupy
  separate namespaces. Undeclared names and duplicate assignments are errors.
- Use `(s * t)` for application, `(s + t)` for sum, `!F` for negation,
  `(F -> G)` for implication and `t:F` for justification. For example,
  `!t:P` denies that t supports P, whereas `t:!P` says t supports its negation.
  A named `check` adds a formula to evaluate in every case.
- Each `case` selects admitted terms with `use` and assigns every atom
  exactly once across the `true` and `false` lists. Cases share declarations
  and have independent evidence sets. Nothing carries over from an earlier case.

The checker accepts up to 8,192 visible model tokens and 100,000 result
rows. Each `by`, `evidence` or `check` clause allows up to 64 occurrences
in total of `(`, `!` and `:` tokens. Exceeding a limit rejects the input
before evaluation. Run `sh tools/regenerate-parser.sh --check` to exercise
the [model tests](../tests/J0ModelTest.java) and [binding and case tests](../tests/J0EvaluationTest.java).

The author supplies the correspondence between words and formulas, the
warrants and the interpretation of challenges. Definitions, source keys and
prerequisite links supply no evidence. Measurements and external EAL
assessments require separate checks. The checker implements no Default
Justification Logic defeat policy.
