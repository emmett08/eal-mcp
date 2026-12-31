# PPL/1 • Pedagogical Progression Language

Two boards give the same reading. The controller can use one command on
the first board. Does that establish that it can use the same command on
both? A reader needs to distinguish the observation, the set of possible
cases and the commands permitted in each case. PPL/1 makes those teaching
dependencies explicit and tests whether the reader can encounter a step
before its prerequisites.

| Language | Question |
| --- | --- |
| [ETO](development.md#check-the-standalone-eto-grammar) | What does the author argue? |
| [EAL/4](language-v4.md) | How can an engineer evaluate the argument? |
| [EJL](ejl.md) | What warrants accepting it in this setting? |
| [PPL/1](ppl-reference.md) | What must the reader understand and when must it be available? |

Each language keeps its own grammar and version. The standalone PPL tools
read ETO and EJL through their existing recognisers. EAL/4 programmes,
generated Rust sources and the installed EAL server keep their existing
interfaces. The [research note](ppl-research.md) explains the evidence and
limits behind the instructional choices.

## Check a manuscript

Use the [manuscript guide](ppl-manuscript.md) to connect chapters and
compare theory-first, example-first and prerequisite-remediation routes.
The [source scan](ppl-discovery.md) finds obligations independently of the
proposed lesson. The [application and risk review](ppl-practice.md)
checks how each calculation supports an engineering decision and how
the chapter treats potential human and AI errors. The
[circuit example](ppl-risks.md) traces two possible errors to their
respective controls and explains how to register an assessment. The optional
[inquiry record](ppl-inquiry.md) checks which findings reach later
chapters and what preparation each capability needs on every route.

```sh
sh tools/ppl.sh discover examples/ppl/board.discovery.json
sh tools/ppl.sh synthesise examples/ppl/controller.ppl --requirements examples/ppl/controller.requirements.json
```

The second command requires Z3. It checks the two chapters and computes
a route for each declared teaching strategy. The existing chapter command
below remains available independently.

## Run the worked example

Use a JDK with `javac` (17 or later), Python 3.10 or later and the
[repository's pinned generator](../tools/antlr4rust.env). The launcher
checks the JAR digest and builds temporary Java classes. Set
`ANTLR4RUST_JAR` to a cached copy for offline use. Otherwise the first
run needs curl and access to the pinned release. Run from the repository
root.

```sh
plan=examples/ppl/board.ppl
spec=examples/ppl/board.requirements.json
sh tools/ppl.sh check "$plan" --requirements "$spec" --details
sh tools/ppl.sh check "$plan" --requirements "$spec" --z3 --smt board.smt2
```

The second command requires one of the Z3 command, a discoverable libz3
or the Python `z3-solver` package, in that order. The SMT file must be new.
The query also runs independently with `z3 board.smt2`.

The [synthetic lesson](../examples/ppl/board.ppl) has 30 steps across
three units, 21 registered source records and two questions.

1. **Try a command.** On the first board L, M and R all work. The reader
   can propose L before learning the general theorem. The handoff carries
   the one-attempt requirement into the later check.
2. **Prove the rule.** In the [mathematical register](../examples/ppl/board.math.json),
   every case with the same observation must accept the same output.
   Conversely, in a finite model with independent choices, selecting one
   common output per observation constructs a rule. Requiring a single
   scarce resource across choices could defeat that construction.
3. **Apply it.** An added short leaves the reading amber. Only NONE works
   on that board. The sets `{L,M,R}` and `{NONE}` have empty intersection.
   Withdrawing `onlyOpen` invalidates `offered`. The proof `choice`
   remains available. `compareOld` may still discuss `offered` as history.
4. **Challenge the test.** An engineer's prompt may induce an assistant
   to test only single faults. A restricted fixture list could produce the
   same omissions. Compare coverage under controlled changes and check
   the expected results independently. The mechanism remains hypothetical.
5. **Test transfer.** Three filter housings each accept a pair of colours.
   Every pair of housings shares a colour. No colour suits all three.
   Two readings suffice. The rubric awards separate credit for the lower
   bound and the construction. Withhold the model answer during assessment.

The expected report contains `structure: pass`, `expired.widen` listing
`offered` and `onlyOpen`, and, with Z3, `solver.status: unsat`. To see a
failure, replace the last line beginning with `shortcut` in a copy with
`shortcut same to receiveBrief;`. This route bypasses the equivalence
statement and proof. The check reports missing steps and unavailable
prerequisites. Z3 can return a concrete route with `status: sat`.

## Author and review a plan

Start with the engineering decision and intended reader. Independently
inventory the sources and promised abilities. Freeze a
[requirements contract](../examples/ppl/board.requirements.json) before
designing routes. Retain its revision and the original source bytes. A
digest detects change relative to that contract. It cannot reveal a
requirement that both author and reviewer overlooked.

```sh
sh tools/ppl.sh digest "$spec"
sh tools/ppl.sh parse "$plan"
sh tools/ppl.sh format "$plan" > board.canonical.ppl
```

Put the contract digest in the header after reviewing the inventory.
`parse` returns the lowered JSON with one-based locations. `format` prints
canonical source and drops comments. Keep instructional content in steps.
These two commands check syntax and lowering only. `check` resolves
references, checks the contract and analyses the routes. File arguments
are relative to the caller. `--root DIR` selects the base directory for
registered sources. The default is the current directory.

For a book, model a chapter or section as a unit. Put language, prompts
and practical argumentation in the introductory prefix when readers will
use them to approach the mathematics. Select the questions and stages for
each decision. Introduce a term once. Teach the constituents before a
compound definition. Link general results to the mathematical inventory
and keep the particulars of a worked case in scoped applications.
Connect units within a plan with matching `handoff` and `receive` events.
Use manuscript inquiry links for questions that continue in another plan. When expanding an excerpt to a whole book, replace its assumed
imports with actual earlier teaching steps wherever the book undertakes
to teach them.

The [reference](ppl-reference.md) specifies every role and contract field.
The original progression-study JSON prototype informed these rules.
Its records require explicit migration. In particular, identify source
owners, split compound definitions, name the basis for each premise and
separate a historical result from the disposition that now holds.

## What the verifier decides

Let the steps be ordered vertices. Each vertex except the last has a
default edge to its successor. A shortcut adds a forward edge. Every
route starts at the first vertex and ends at the last. Keep a set of
visited events and a set of active events. Initialise both with the
imports. At a step with prerequisites N and historical references H,
require N to be active and H to have been visited.

For a normal event, add its ID to both sets. For a revision, remove the
withdrawn events and all their transitive users from the active set.
The revision itself persists as the fact that a change occurred. It
cannot restore a withdrawn premise. A later comparison can refer to the
earlier result through `history` and state its original boundary. A new
claim needs current support.

Every route must visit all compulsory steps. At the conclusion all
designated question dispositions and transfer tasks must still be active,
even if omitted from the author's final dependency list. An exercise can
dispose of an empirical question without supplying a premise.

The Python pass intersects guaranteed knowledge at joins and follows
reverse dependencies on withdrawal. `expired` lists possible expiries.
`--details` includes the guaranteed final `active` set, source-to-step
and step-to-source maps, anchor occurrences and teaching owners.

The independent QF_LIA query uses a Boolean `rN` for a visit to step N
(numbered from zero). Integer `cN` chooses the default edge at zero or a
numbered shortcut. Each visit equals the disjunction of its selected
incoming edges. Forward support sets track the effects of withdrawals.
The query asks whether a compulsory visit, prerequisite, withdrawal or
history check can fail. SAT supplies one witness. UNSAT excludes such
routes within this finite graph. Unknown, exhaustion or disagreement
with the Python analysis cannot earn a pass. Both methods share the
lowered graph and the final obligations.

The JSON report lists diagnostics with a code, message and, where
available, a step and position. Fix the first failed dependency before
reviewing downstream issues. The CLI uses exit 0 for success, 1 for
failed checks, 2 for usage or input errors and 3 for an incomplete check.
A definite violation can still fail when additional evidence is unavailable.
The recogniser has a 20-second limit per invocation. The Z3 query requests
a ten-second budget.

## Trace print and screen editions

Use `--rendered DIR --details` to check every named edition. For each
edition place `output.pdf`, `inventory.json` and `mapping.json` in
`DIR/<edition>/`. Supply observations from the final pagination. Use the
report's `digest` for the plan and the SHA-256 of the PDF bytes for the
edition. The following extract illustrates a pattern and its note. A
complete inventory must also include every other material block.

```json
{
  "plan": "<plan digest>",
  "sha256": "<PDF digest>",
  "page_count": 2,
  "patterns": {"RS001": "Anaphora"},
  "elements": {
    "p1": {"kind": "paragraph", "page": 1},
    "use1": {"kind": "pattern", "page": 1, "pattern": "RS001", "note": "fn1"},
    "fn1": {"kind": "footnote", "page": 1, "pattern": "RS001",
            "name": "Anaphora", "explanation": "Successive clauses begin with the same words."}
  }
}
```

The corresponding map is
`{"p1":["opening"],"use1":["opening"],"fn1":["opening"]}`.
Each block needs one or more distinct event IDs. Every event needs a
teaching block. The report includes the map and its inverse.

| Physical block | Permitted teaching roles |
| --- | --- |
| definition, assumption, theorem, proof | `define`, `assume`, `state`, `prove` respectively |
| application, transfer | `apply`, `transfer` respectively |
| exercise | `exercise` or `transfer` |
| conclusion | `conclude` or `answer` |
| question, algorithm | `question`, `procedure` respectively |
| paragraph, figure, caption, equation, list, table, note | Any event |

Definitions identify a single event. Definitions, assumptions, statements,
proofs, applications, exercises, transfers and conclusions require typed
blocks. A footnote or pattern alone cannot teach a step. Each registered
pattern may occur once per physical page. Each occurrence requires its
own same-page footnote with the registered name, an explanation and the
same event links. Check both editions after any change in pagination.

Edition names match `[A-Za-z][A-Za-z0-9_-]{0,63}`. Block and pattern IDs
match `[A-Za-z0-9][A-Za-z0-9_.:-]{0,127}`. Bounds per edition are 100,000
pages, 10,000 elements, 1,000 patterns, 2 MiB per JSON file and 64 MiB per
PDF. Supply at most 16 editions. The checker compares the PDF header and
digest against the supplied observations. Actual pagination, extraction
coverage, meaning and visual quality need independent inspection.

## Use the optional MCP adapter

With the official Python SDK (`mcp>=1.29,<2`) run the separate stdio host
from the repository root.

```sh
sh tools/ppl.sh serve --requirements examples/ppl/board.requirements.json --root . --z3
```

Each read-only tool accepts exactly `{"source":"<complete PPL/1 text>"}`.
`ppl_parse` returns the lowered plan, `ppl_format` returns canonical text,
`ppl_verify` returns the check report and `ppl_trace` adds the detailed
maps. With a manuscript contract, both verification tools also run Z3 for
the declared profiles. Use `ppl_trace` for full route orders.
The operator selects the contract, paths, editions and solver. Use
a trusted contract and only expose source identifiers appropriate for
the client. A successful transport exchange says nothing about the
correctness of a proposed lesson.

## Acceptance and remaining evidence

Run `sh tools/regenerate-parser.sh --check`. The suite checks the existing
EAL/4 generated files, creates temporary Java and Rust recognisers, runs
the Java suites and exercises the Python checker. Solver and MCP tests
requiring absent optional dependencies report skips. The tests include
route enumeration, source mutations, a removed command, competing fault
models, synthetic edition inventories and a subprocess MCP exchange.

Report three separate judgements.

- **Structural completeness** covers declared obligations, sources and
  routes. Without edition observations the report says `rendered: unverified`.
- **Semantic adequacy** needs an independent reconstruction of the
  arguments, proofs, applications and scoring key. The tool returns
  `semantic_adequacy: unassessed`, even for a well-formed plan.
- **Reader learning** requires observations of people doing the new task.
  The tool returns `reader_learning: unmeasured`. The designed task and
  its model answer cannot establish performance.
