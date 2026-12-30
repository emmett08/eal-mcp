# Synthesise a reading order for each reader profile

The [controller manuscript](../examples/ppl/controller.ppl) introduces
finite sets through the sampling rates supported by three devices. A
second chapter uses sets and functions to decide which command works
on every board with the same scan. Can the reader try the two boards
before the proof? What preparation does a reader who knows tables but
has yet to study functions need?

Run from the repository root with the [PPL tools](ppl.md) and Z3.

```sh
sh tools/ppl.sh synthesise examples/ppl/controller.ppl --requirements examples/ppl/controller.requirements.json
```

Manuscript synthesis always uses Z3. The JSON report lists each route's
`order`, selected preparation, omissions and solver result. For a shorter
report use `check` with the same inputs. Use `--rendered DIR` for records
under `DIR/<chapter>/<edition>/`. The command leaves both chapters intact.

## Declare the manuscript

The [grammar](../grammar/PPL.g4) accepts a manuscript as a second entry
point. Names, strings and digests follow the [chapter language](ppl-reference.md).
An optional [inquiry declaration](ppl-inquiry.md) binds scoped questions,
capabilities and assessment arguments. Declare chapters, supplies,
profiles and routes after it in that order.

```ebnf
manuscript = "PPL/1" "manuscript" name "contract" string
             "{" inquiry? chapter+ supply* profile+ route+ "}" EOF
inquiry    = "inquiry" string ";"
chapter    = "chapter" name ";"
supply     = "supply" name "." name "from" name "." name ";"
profile    = "profile" name "knows" "[" (name ("," name)*)? "]" ";"
route      = "route" name "for" name style ";"
style      = "theory-first" | "example-first" | "remediation"
```

For example, `supply Board.finiteSets from Primer.sets;` binds a local
import in Board to the definition step called `sets` in Primer. The
supplier must precede the consumer and remain active on every original
route. It must be a compulsory general definition, background step or
proof. A component of a compound term requires a definition. The checker
reports missing, expired, circular and forward dependencies. Knowing an
entry skill cannot waive a declared chapter dependency.

## Fix the requirements

Use the [controller contract](../examples/ppl/controller.requirements.json)
as a template. Compute the header digest with
`sh tools/ppl.sh digest examples/ppl/controller.requirements.json`
after reviewing the contract.

| Member | Meaning |
| --- | --- |
| `format`, `manuscript` | `"PPL-manuscript/1"` and the manuscript name |
| `order`, `chapters` | Chapter names in declared order and a record for each chapter |
| `profiles` | Each profile's list of distinct known entry skills |
| `routes` | Each route's `profile` and `style`. Every profile needs a route. |
| `skills` | Entry skill names and descriptions |
| `lessons` | Available preparation, keyed by lesson name |
| `inquiry` | Only when declared, the `path` and raw `sha256` of the PPL-inquiry/1 record |

Each chapter record has six fields. For `plan`, `requirements`,
`discovery` and `practice`, provide a relative `path` and the `sha256`
of the file bytes. Paths must stay within `--root`, which defaults to the
current directory. The [discovery record](ppl-discovery.md) identifies
material to teach independently of the lesson. The [practice review](ppl-practice.md)
checks applications and failure mechanisms. Map each chapter import in
`imports` to a qualified supplier or an entry skill. For `preview`, list
the local IDs of concrete trial steps to position relative to theory.
Use an empty list for a chapter with no trial to move.

## Compare routes

Each chapter must first pass coverage, reference and semantic checks.
Python and Z3 must agree that no authored shortcut admits an invalid
route. The planner takes a shortest permitted path by event count in
each chapter. It preserves chapter order, opening and closing steps,
the introductory prefix, dependencies, historical references and the
boundaries at which premises change.

Theory comprises statements, proofs and their prerequisites outside the
fixed introductory prefix. A trial may use evidence, a local assumption,
a demonstration, a derivation or a procedure. At least one chapter must
pair a trial with theory for the first two styles.

| Example route | Constraint and result |
| --- | --- |
| `proofFirst` | `theory-first` places theory before the paired board observations. |
| `tryFirst` | `example-first` puts those observations before the theory. Applying the theorem still requires its proof. |
| `prepare` | `remediation` supplies missing skills before the first chapter, then follows the selected path in authored order. |

The first two styles require every entry skill used by the manuscript.
The third can use a lesson only if the profile already knows all its
`requires`. Lessons cannot depend on newly acquired skills. Each lists
a non-empty set of skills it `teaches`, an `instruction` and an integer
duration of 1 to 1,440 `minutes`.

Let M be the missing skills and T the total minutes of all accessible
lessons teaching at least one member of M. The selected lessons must
cover M. For a selection with N skill mentions and D minutes, the
reported cost is (T + 1) × N + D. Minimising this cost first minimises
`repetition` (N − |M|), then time. Repetition includes teaching skills
already known or outside M. Fewer lessons break a remaining tie.

In the example, the technician knows tables. The three-minute lesson
repeats tables. Of the two lessons covering functions alone, the
six-minute `@mapping` lesson is shorter. It adds no redundant skill and
costs (19 + 1) × 1 + 6 = 26. All routes omit the optional reminder.

## Interpret the result

Z3 chooses lesson membership and checks strict precedence constraints.
An `optimal` result requires a feasible selection and an `unsat` result
for a strictly cheaper solution. Python reconstructs a linear order,
checks coverage and precedence and replays the chapter dependencies,
semantic rules and source links. Conflicting requirements can make a
route infeasible. Solver unavailability, an exhausted ten-second search
budget or an unverified witness leaves synthesis incomplete.

Allow up to 128 chapters, 8,192 authored events, 1,024 entry skills,
256 lessons, 64 profiles and 64 routes. Each planning graph admits
8,192 nodes including candidate lessons and 131,072 precedence edges.
The guarantee covers the selected paths and declared choices. The
planner does not search all chapter permutations, minimise repeated
prose or measure comprehension. Inspect the resulting order and assess
unaided transfer before drawing conclusions about learning.
