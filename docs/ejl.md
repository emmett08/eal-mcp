# Epistemic Justification Language (EJL/1)

An engineer has a measurement of 4 Ω. Can the engineer use 4.05 W as an upper
bound when sizing the load for a bench test? The answer depends on which
resistor was measured, the error bound and the current during the test.

The [EJL grammar](../grammar/EJL.g4) records three distinct relations in
a UTF-8 `.ejl` file. The [synthetic resistor example](../examples/ejl/resistor.ejl)
illustrates all three.

| Question | EJL record | What the record says |
| --- | --- | --- |
| What must an engineer understand to assess a claim? | `applies_to` and `requires` | Claim C3 needs the concept of resistance. Interpreting the resistance estimate also requires an error bound. |
| What grounds support accepting the estimate? | `justification` on a proposition | The meter argument and the voltage–current calculation cite different records. A challenge to the meter need not affect the calculation. |
| What warrants using that estimate for a decision? | `reliance` | A separate argument addresses the proposed use of the estimate under the operating conditions of the test. |

In the example, `eal:bench.C1` says the installed part has a resistance
between 3.95 Ω and 4.05 Ω at 20 °C. A technician could accurately measure
the spare resistor. That would undercut the inference from the meter
reading to the installed part's resistance. The voltage and current measurements
on the installed part could still support the estimate.

In the second test, positive bounds on voltage and current give
`3.96/1.002 ≤ R ≤ 4.04/0.998` in ohms. Rounding outwards gives
`3.95 ≤ R ≤ 4.05`. For an ohmic load at the stated temperature,
`P = I²R` then gives `P ≤ 4.05 W` when `|I| ≤ 1 A`. If the current can
reach 2 A, the same resistance interval permits 16.2 W. The grounds for
accepting the resistance interval can survive a change that invalidates the
power bound. EJL records the dependency. It performs no physical calculation.

The [Justification Logic evaluator](ejl-justification-logic.md) checks
which terms support each proposition in six specified models of this case.
A companion file supplies the formulas and the evidence admitted in each model.

## Authoring a background note

```text
discipline Measurement {
    concept Reading {
        definition "The value shown by an instrument."
        applies_to [bench.C3]

        distinction ReadingAndIdentity {
            proposition "A correct reading can be attributed to the wrong component."
            justification "Two components can carry the same label on different boards."
            example "A technician measures R1 on the spare board."
            scope "Tests that identify a component by its board label alone."
            applies_to [bench.C3]
        }
    }
}
```

The entry rule is `document`. Each file contains one or more named disciplines.
Within each discipline, concepts and propositions may appear in any order.
Within a block the fields follow the order below.

* A `concept` has one `definition`. Use a reference to the authoritative
  definition wherever one exists. Otherwise supply the meaning as text.
  An optional `requires` list names prerequisite concepts. Zero or more
  `example` texts, an optional `applies_to` list and named `distinction`
  blocks may follow.
* A `distinction` identifies a difference involving the enclosing concept.
  Its `proposition` states the difference. A standalone `proposition` in a
  discipline has a name and begins with `statement`. Either form takes text
  or a reference to an EAL claim, then an optional `requires` list.
* Both forms need at least one `justification` and a common `scope`.
  A justification is a reason in words or a reference to an EAL argument.
  Any examples, optional `source` list and challenges before the next
  justification or scope belong to that reason alone. Examples illustrate
  the reason. Source keys identify records or literature. Reusing a source
  preserves its identity and supplies no additional independent observation.
* Before `scope`, `defeater underminer` challenges a ground of the current
  reason and `defeater undercutter` challenges the inference. After `scope`,
  `defeater rebuttal` states a challenge to the proposition. Each takes
  explanatory text. These are potential defeaters. EJL leaves their success
  and the acceptability of each reason open.
* An optional `applies_to` list identifies claims whose assessment needs
  this background. A reader needs the linked material and its transitive
  prerequisites. These links add no premises, backing or evidence.
* Each optional `reliance` block names a decision in words, cites an EAL
  argument under `justification` and states its own `scope`. The reference
  directs a reviewer to the warrant for that use. An absent block leaves
  reliance unaddressed. Neither a block nor a successful check grants
  permission to act.

## Names and resolution

Names are case-sensitive ASCII identifiers matching `[A-Za-z_][A-Za-z_0-9]*`.
The grammar reserves its lower-case keywords. Use non-empty comma-separated
lists without trailing commas. Double-quoted text can span lines and contain
Unicode. Escape a quote as `\"` and a backslash as `\\`. The lexer retains
whitespace, `//` line comments and `/* … */` block comments on the hidden
channel. Inside quotes these comment markers are literal.

| Position | Example | Expected target |
| --- | --- | --- |
| `requires` | `Resistance`, `Metrology.ErrorBound` | Concept in the current or named discipline |
| `definition` | `def:bench.Resistance`, `eal:bench.ErrorBound` | Registered ETO definition owner or EAL definition |
| `statement` or the proposition in a distinction | `eal:bench.C1` | EAL claim |
| `justification` including one inside `reliance` | `eal:bench.MeterArgument` | EAL argument |
| `source` | `BenchLog`, `Calibration-17` | Bibliography or evidence key |
| `applies_to` | `component-test.C3`, `eal:bench.C2` | ETO claim C₃ or EAL claim |

ETO topics match `[a-z][a-z0-9-]*`. Claim citations use positive ASCII
indices without leading zeros. An EAL reference starts with a project topic
or namespace followed by one or more dot-separated names. A hyphenated
project topic identifies an external catalogue entry. It does not extend
EAL identifiers. Source keys start with a name and may also contain
`:`, `+` and `-` followed by a further key character.

## Link an outline to a companion

Suppose a meter manual specifies that the display holds a value until
the next sample. An outline can cite the manual and link to the argument
explaining the importance of that specification.

```text
C₁ A delayed sample can conceal a change (bib:MeterManual) (ejl:meter.Delay).
```

The companion uses the same bibliography key for the particular reason
that depends on the manual.

```text
discipline Measurement {
    proposition Delay {
        statement "The displayed value alone can leave the present value uncertain."
        justification "The display holds its previous sample. The input could change or remain constant before the next sample, with the same display in either case."
        source [MeterManual]
        scope "A held display and an input that can change between samples."
        applies_to [meter.C1]
    }
}
```

The [pair resolver](../examples/eto/EJLCompanion.java) checks one supplied
outline and its self-contained companion. The topic `meter` identifies the
outline. The name `Delay` must pick out a unique standalone proposition
across the disciplines in that companion. The checker derives local claim
names from the outline and checks the remaining EJL references against
the supplied catalogue.

```java
var links = EJLCompanion.resolve("meter",
        new ETOReferences.Source("meter.eto", outline),
        new EJLReferences.Source("meter.ejl", background),
        Map.of("MeterManual", EJLReferences.Kind.SOURCE));
```

Each `ejl:` anchor must match a local claim in the proposition's
`applies_to` list. An anchor on another primitive belongs to its nearest
enclosing claim. Conversely, each such local application of a standalone
proposition requires a corresponding anchor. The resolver preserves
distinct occurrences in outline order. Concept and distinction references
remain independent of these pairs.

The manuscript resolves `bib:` separately. EJL uses `source [MeterManual]`
on a justification. Both can cite one source without creating independent
evidence. Use `knowledge:` for a disciplinary prerequisite and `djl:` for
a Default Justification Logic analysis. The optional [J₀ model](ejl-justification-logic.md)
tests support for formulas in specified cases. Resolving an `ejl:` link
neither runs that model nor determines whether a reason is sufficient.

## What the checks establish

Run `sh tools/regenerate-parser.sh --check` from the repository root.
The [regeneration check](development.md#regenerate-the-parser-when-the-grammar-changes)
generates temporary Rust and Java recognisers. The [tests](../tests/EJLGrammarTest.java)
exercise the Java recogniser and [reference visitor](../examples/ejl/EJLReferences.java).

1. `EJLReferences.parse(source)` rejects lexical and syntax errors and consumes
   the entire document. A syntactically correct fragment can still contain
   unknown names.
2. `EJLReferences.resolve(files, catalogue)` collects declarations across
   the supplied files before checking uses. Each discipline has one declaration.
   Concepts and standalone propositions share its namespace. Distinctions
   are local to their concept. Forward references work across files.
3. Resolution rejects blank text, duplicate names, repeated list entries,
   unresolved targets, wrong kinds and prerequisite cycles. The caller supplies
   each external spelling and its declared kind in a catalogue. The visitor
   reports direct links with one-based line and column numbers and orders concepts
   with prerequisites first. The parse tree retains the prose and its grouping.

The test catalogue stipulates names and kinds for the example. A project
catalogue should use the relevant revisions of the cited artefacts. Reviewers
still need to check the source, the conclusion and assessment of each cited
argument and the conditions under which the decision depends on it.

## Design boundary

[OMDoc](https://kwarc.info/people/mkohlhase/papers/omdoc-semantics.pdf) and
[sTeX](https://kwarc.info/people/mkohlhase/submit/cicm25-snify.pdf) motivate
reusing concepts across presentations. An EJL note can supply background for
several chapters without changing an outline or an [EAL/4 definition](language-v4.md#named-definitions).
Adding the reading order to an evidence programme would couple an editorial
choice to the programme being assessed.

[Justification Logic](https://plato.stanford.edu/entries/logic-justification/)
distinguishes explicit reasons from the additional assumption of factivity.
[Pandžić’s default framework](https://doi.org/10.3233/AAC-200536) makes
warrants and their defeat amenable to formal analysis. EJL records reasons
and the targets of challenges. The optional standalone evaluator implements
non-factive J₀ model checking. The EAL/4 CLI and MCP server continue to
accept EAL/4. Reading an EJL file runs no solver and generates no manuscript.
