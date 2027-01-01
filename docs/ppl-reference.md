# PPL/1 language reference

A `.ppl` plan orders the steps a reader takes. A separate JSON contract
records what the author has undertaken to teach. The checker matches both
against registered sources. The [guide](ppl.md) covers execution, route
checks and rendered editions. The [grammar](../grammar/PPL.g4) defines the
concrete syntax.

In the [board plan](../examples/ppl/board.ppl), `joint` identifies a step.
`CommonAction` names the term it defines. The components identify earlier
definition steps, so a reader can find where each term was introduced.

```ppl
define joint "A common action for C(y) belongs to every allowed set A(x) with x in C(y). Equivalently, it belongs to the intersection of those sets."
  needs [allowed, cell]
  components [allowed, cell]
  sources ["eto:rules.W1"]
  term CommonAction
  scope "general";
```

The corresponding entry under `obligations` in the
[contract](../examples/ppl/board.requirements.json) fixes the dependencies
and term while allowing the wording to change.

```json
{
  "joint": {
    "unit": "theory",
    "role": "define",
    "requires": ["allowed", "cell"],
    "sources": ["eto:rules.W1"],
    "term": "CommonAction",
    "components": ["allowed", "cell"],
    "scope": "general"
  }
}
```

The [manuscript entry point](ppl-manuscript.md) composes these plans
using their names and frozen file references. It adds profile and route
declarations without changing chapter syntax.

## Syntax

In this overview, `+` means one or more, `*` means zero or more and `?`
marks an optional group. Each list takes comma-separated entries without
a trailing comma.

```ebnf
document  = "PPL/1" "plan" name "contract" string "{" unit+ shortcut* "}" EOF
unit      = "unit" name "{" step+ "}"
step      = role name string attribute* ";"
shortcut  = "shortcut" name "to" name ";"
attribute = listField "[" (name ("," name)*)? "]"
          | "sources" "[" (string ("," string)*)? "]"
          | "anchors" "[" (anchor ("," anchor)*)? "]"
          | idField name
          | textField string
          | mapField "{" (binding ("," binding)*)? "}"
binding   = name ":" string
```

Names match `[A-Za-z][A-Za-z0-9_-]*` and are case-sensitive. Keywords can
serve as names. `first-cell`, `Q_2` and `question` are valid. `_cell`,
`2Q` and `board.G2` are outside this name syntax. Qualified source keys
and anchors have their own forms below.

Use UTF-8 and double-quoted strings with JSON escapes. Escape control
characters. Unicode surrogate escapes must form valid pairs. Spaces,
tabs, line breaks and `//` comments outside strings carry no meaning.
The header string contains 64 lower-case hexadecimal digits.

| Field form | Fields | Example |
| --- | --- | --- |
| `listField` | `needs`, `components`, `withdraw`, `history` | `needs [choice, paired]` |
| `idField` | `term`, `question`, `finding`, `challenge`, `topic`, `partner`, `worked` | `finding verdict` |
| `mapField` | `premises`, `rubric` | `premises {paired: "stipulated: Both boards give the same scan."}` |
| Source list | `sources` | `sources ["eto:board.G1"]` |
| Anchor list | `anchors` | `anchors [question:board.CommonCommand]` |
| `textField` | All other role fields below | `result "CellChoice"` |

Attributes may appear in any order, once each. Map keys are unique.
Each step requires its own text, `needs` (possibly empty), non-empty
`sources` and exactly the fields for its role. `anchors` is optional.
Required prose must contain more than whitespace and cannot consist of
a lone hyphen. Lists of names, sources and anchors exclude duplicates.

## Roles and their additional fields

| Role | Required fields | Meaning and constraints |
| --- | --- | --- |
| `problem` | None | Open the plan. Each problem may depend only on imports. |
| `question` | None | Ask a question. The contract specifies where the plan answers it, limits the claim or sets an exercise. |
| `recall` | None | Revisit earlier material. |
| `background` | None | Supply general prerequisites. |
| `define` | `term components scope` | Define one unique term. Every component must be an import or earlier definition listed in `needs`. A primitive can use `components []`. |
| `assume` | `scope` | State a condition on which later reasoning depends. |
| `evidence` | `scope` | Introduce input to the worked case. |
| `state` | `result` | Announce a general mathematical result. Only its proof can require this step. |
| `prove` | `result` | Require the corresponding statement. Give one proof step per result. |
| `derive` | None | Draw a finding from earlier material. |
| `demonstrate` | None | Show how to perform a task. |
| `procedure` | `inputs obtain operation warrant output stop remedy` | Describe the inputs, their acquisition, the operation and its justification, what it produces, when to stop and how to proceed. |
| `apply` | `result premises scope status` | Require the proof and bind the premises for a specific case. |
| `challenge` | `mechanism rival discriminator actors status` | Explain a possible failure, give a distinct rival explanation and say how to distinguish them. Use `status "hypothesis"`. |
| `mitigate` | `challenge control justification cost residual` | Require the named challenge and describe the proposed control and remaining risk. Every challenge needs a mitigation. |
| `revise` | `withdraw` | Withdraw one or more required imports or steps of type `assume`, `evidence`, `apply`, `derive` or `answer`. |
| `compare` | `history boundary` | Cite at least one previously visited step for comparison. Keep these IDs out of `needs`. |
| `answer` | `question finding` | Require the named question and a finding of type `apply`, `demonstrate`, `derive`, `prove`, `evidence` or `mitigate`. |
| `limit` | `impact reopening` | Say what remains unresolved, why it matters and when to reconsider it. |
| `exercise` | `criterion` | Assign work and give a criterion for assessing it. |
| `handoff`, `receive` | `topic scope partner` | Pair two steps in different units. Each names the other with identical topic and scope. The receiving step requires its partner as its sole handoff. |
| `transfer` | `worked task context solution rubric fatal status` | Require a worked `apply`, `demonstrate`, `derive` or `prove` step. Give an independent task, marking criteria and a disqualifying error. Use `status "designed"`. |
| `conclude` | None | Close the plan with the findings and limits that still apply. |

### Dependency rules

Step IDs are unique across units and cannot shadow imports. Every `needs`
entry names an import or an earlier step. Only a matching `mitigate` may
require a `challenge`. Only `exercise`, `limit`, `compare` and `conclude`
may require an exercise. These four roles and `question`, `answer`,
`handoff`, `receive` and `challenge` may require a `question`, `limit`,
`handoff` or `compare` step.

General dependencies begin with imports. General definitions and
assumptions use `scope "general"`. Those steps, `background`, `state`
and `prove` may depend only on general material. A case observation cannot
supply a premise of a general proof. Term names must also be distinct from
imports.

Each `apply` has a scope other than `"general"`. Bind each contracted
premise exactly once and include it in `needs`. Eligible premises are
imports, assumptions, evidence, derivations and proofs. Bind every direct
assumption or evidence step and every local assumption or evidence step
inherited through dependencies. Write each value as `"mode: reason"`.
Modes `stipulated`, `simulation` and `open` force `status "conditional"`.
Modes `measured`, `cited` and `derived` also permit `"supported"` if no
dependency carries a conditional application. Measurement and citation
require evidence events for a supported application. A derived basis
requires a derivation or proof. Changing the label on a stipulation
does not establish the premise. A supported imported application also
requires a [use review](ppl-proof-links.md#reviewed-instantiations).
A `revise` step records a change and breaks this inheritance.

## Requirements contract

Use a UTF-8 JSON object with the members in this table. The JSON reader
rejects duplicate keys and non-finite constants.

| Member | Value |
| --- | --- |
| `format` | `"PPL-requirements/1"` |
| `plan` | The plan name in the header |
| `revision`, `audience` | Non-empty strings identifying the revision and intended readers |
| `units` | Ordered array of distinct unit names matching the plan |
| `before_theory` | A prefix of `units`, possibly empty, in which `state` and `prove` are forbidden |
| `imports` | Object mapping each entry name to a description of its origin or assumed knowledge |
| `proof_exports`, `proof_imports` | Optional [theorem interfaces and instantiations](ppl-proof-links.md) for checked cross-chapter use |
| `documents` | Object mapping document identifiers to file records |
| `obligations` | Object with one entry for each step ID and no others |
| `questions` | Non-empty object mapping each question ID to a distinct required `answer`, `limit` or `exercise` that needs it |
| `outcomes` | Non-empty array of assessment records, one for each transfer step |
| `editions` | Non-empty array of distinct edition names |

Every obligation specifies `unit`, `role`, `requires` and `sources`.
The names in `requires` form a subset of `needs`. The `sources` and
optional `anchors` arrays match the step in order. Omitted `anchors`
means `[]`. Only a `recall` or `exercise` may set `optional` to `true`.
The default is `false`.

Include exactly those of `term`, `components`, `scope`, `result`,
`premises`, `withdraw`, `history`, `topic`, `partner`, `question`,
`finding`, `challenge`, `worked` and `status` that the role uses.
Copy the step values as JSON strings or arrays, except for `premises`,
which lists the required keys as a non-empty array of names.
For example, `"premises": ["duty", "paired"]` fixes both bindings.
The plan supplies the reasons.

Every answer belongs to its assigned question. A handoff can carry a
question to a later unit, where it still needs a disposition. An exercise
that fulfils this duty must be compulsory.

An assessment record has exactly four fields.

```json
{
  "worked": "verdict",
  "transfer": "transferCase",
  "ability": "Determine how many distinguishable observations a new task requires and justify a rule attaining the bound.",
  "criteria": ["intersection", "minimum", "construction"]
}
```

The `worked` ID must match the one on the transfer step. Describe the
target ability in a non-empty string. The non-empty `criteria`
array gives the exact set of `rubric` keys. Each key needs a description.
The task must differ from every earlier step text and transfer task after
case folding and collapsing whitespace.

### Digests and limits

The header binds the plan to the SHA-256 of the contract serialised as
UTF-8 using Python `json.dumps` with `sort_keys=True`,
`ensure_ascii=False`, `separators=(",", ":")` and `allow_nan=False`.
The plan digest uses the same encoding on the parsed object
(`version`, `plan`, `contract`, `units`, `steps` and `shortcuts`) with
one-based `line` and `column` removed from steps. Formatting and comments
leave the digest unchanged. Array order and the wording inside strings
matter.

Allow up to 1,024 steps, 1,024 imports and 1,024 distinct shortcuts.
Each shortcut must skip at least one step and point forwards. An example
is `shortcut receiveBrief to checklist;`. Register 1–64 documents. The
plan, contract and each source or companion file have a 2 MiB individual
limit. Distinct resolved source and companion files together may occupy
up to 16 MiB.

## Source resolution

Document identifiers combine a kind (`eto`, `ejl`, `math`, `brief` or `review`)
with a colon and a topic matching `[a-z][a-z0-9-]*`. A file record
contains only `path` and `sha256`, the lower-case digest of the original bytes.
The path is relative to the configured root and must resolve to a file
within it. This entry registers the [rules outline](../examples/ppl/rules.eto).

```json
{
  "eto:rules": {
    "path": "examples/ppl/rules.eto",
    "sha256": "d2e794997bee8a315c040fecfcebd836675ae9083105a0a4b1ceb2a62a93fbd2"
  }
}
```

Register a [review file](ppl-risks.md) as `review:topic` when the matching
outline uses `fallacy:` or `assessment:`. The checker resolves these anchors
directly against that file. For the other four kinds append a dot and a
record key matching `[A-Za-z0-9][A-Za-z0-9._:-]*`. Every cited record must
exist and every registered record must be cited.

| Reference | Resolution |
| --- | --- |
| `eto:rules.W1` | Outline label `W₁`. Subscript digits become ASCII digits. A supporting site inherits its enclosing claim as owner. |
| `ejl:rules.Choice` | Unique proposition `Choice` in the [EJL document](../examples/ppl/rules.ejl). Each step cites exactly the EJL links on its selected ETO sites. Across documents the proposition and owning claim pairs must match EJL `applies_to` pairs, excluding `eal:` targets. |
| `brief:board.Setup` | Key in a [JSON object](../examples/ppl/board.brief.json) of non-empty teaching descriptions. |
| `math:board.CellChoice` | Globally unique result key in a [mathematical inventory](../examples/ppl/board.math.json). The statement, proof and local applications cite this record. A typed import identifies the provider’s record through its alias. |

Each mathematical record contains `statement` and `proof` strings and a
`requires` array of distinct result keys or imports. The statement or proof
must require the earlier proof step for each result dependency, or the
import itself. The inventory must match the stated and proved results
exactly. An optional `companion` object contains `file` (a file record)
and `marker` (a non-empty literal occurring exactly once in the UTF-8 file).

### ETO anchors

[Versioned mathematical references](eto-mathematics.md) belong to the ETO
source index. The manuscript resolves these references across chapters.
The PPL `anchors` list below contains the teaching and risk links.

An unquoted anchor has a kind, a colon and a project reference matching
`[a-z][a-z0-9-]*\.[A-Za-z_][A-Za-z0-9_]*`, except where the table permits
or requires a catalogue code. Each `d` stands for one decimal digit.
Every anchor must occur on a cited ETO site. Cover each occurrence of
these kinds wherever the outline uses it.

| Kind | Binding rule |
| --- | --- |
| `problem`, `question` | Bind to the corresponding role. A question has one ETO declaration and one teaching owner. |
| `stage` | Identifies an activity on any step. |
| `answers` | Bind to an `answer` naming the earlier question step for that target. |
| `builds` | Require an earlier step citing the target ETO label, as in `builds:board.G2`. |
| `raises` | Target a declared question with a teaching owner. |
| `bias`, `failure`, `interaction` | Bind to `challenge`. Catalogue forms are `bias:Hdd.dd`, `failure:Fdd.dd`, `failure:Xdd` and `interaction:Idd`. |
| `mitigation` | Bind to `mitigate`. Catalogue form `mitigation:Mdd`. |
| `residual` | Bind to `mitigate` or `limit`. |
| `fallacy` | Bind to `challenge`. Requires the code form `fallacy:RAddd` and a registered test. |
| `risk` | Declare one occurrence on one `challenge`. |
| `interacts` | Bind to the new occurrence’s `challenge` and require a dependency on a control for the earlier occurrence. |
| `mitigates` | Bind to a `mitigate` that names the declaration’s challenge. |
| `remains` | Bind to that control or a `limit` that depends on a control for that occurrence. |
| `assessment` | Keep with the reviewed occurrence, test, control or residual. Resolve the site and status in the review file. |

The [risk reference](ppl-risks.md) describes how to combine these anchors.
Python consumers can use `sources.ANCHOR_KINDS` for all seventeen kinds.
`sources.KINDS` retains the original eleven for existing chapter inventories.

Within one outline, `answers` and `builds` must point to earlier sites.
A catalogue code identifies a reference by form. Reviewers must check
its meaning and applicability against the catalogue.

## Review boundary

The checker establishes structural coverage relative to the supplied
contract. Reviewers still need to identify omissions in that contract,
read each definition for undeclared terms, verify the mathematics and
assess the justification of each premise. A transfer rubric specifies how
to score a future attempt. Claims about learning require reader performance
data. See the [research note](ppl-research.md) for assessment design.

See [Motivation and cumulative development](ppl-development.md) for the optional manuscript development contract, route checks and disclosure controls.
