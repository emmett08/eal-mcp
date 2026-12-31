# Find instructional omissions in PPL/1

An author can leave the same proof out of both a lesson and its teaching
contract. Agreement between those two records would conceal the omission.
Start from a separate source list, inventory the results and check the
lesson against both records.

## Find dependencies across outlines

```sh
sh tools/ppl.sh outlines path/to/theory
```

The scanner visits regular `.eto` files under the given directory. It
skips symbolic links and parses each outline with the ETO recogniser. It
indexes every explicit `def:` declaration and `uses:` reference. A named
definition needs a unique owner on a D site. A D site can declare at most
one name. For each use in a different file, the report gives an edge from
the provider to the consumer, with the definition label and each use site.
Several terms can contribute to one edge.

A missing or ambiguous provider fails the scan. A directed cycle also
fails and the report includes one closed path. Use the `edges` table to
identify the terms that force the cycle. An author might introduce a
shared concept earlier, or divide a chapter into smaller units and check
their dependencies separately. The scan tests whether some whole-chapter
order could satisfy these explicit cross-file dependencies. It assigns no
reading order to filenames. It leaves local reference order to the ETO
resolver and actual instructional order to the manuscript check.

Use a real directory containing at most 50,000 entries, 256 outlines,
2 MiB per outline and 16 MiB of outline text in total. The report includes
the scanned paths and file digests. Review the file list for omissions.
An unmarked use in prose is invisible to this graph.

## Find requirements before writing a lesson

```sh
sh tools/ppl.sh discover examples/ppl/board.discovery.json --root .
```

The command reads the [discovery record](../examples/ppl/board.discovery.json)
and its pinned sources. It can run before the chapter contract or plan
exists. Start with `format`, `documents` and any relevant TeX files with
empty bindings. The output lists the source sites, candidate teaching
roles, registered results, anchor occurrences and TeX blocks. Review these
candidates, record the intended owners and freeze the discovery record
separately. A successful scan means the sources could be read. The
manuscript check compares the result with the chapter contract and plan.

| Member | What to supply |
| --- | --- |
| `format` | `"PPL-discovery/1"` |
| `documents` | Independently selected ETO, EJL, mathematical, teaching and review files, using the [PPL source declarations](ppl-reference.md#source-resolution) |
| `definitions` | Each definition step ID mapped to its one term ID |
| `assumptions` | Each assumption step ID mapped to its scope |
| `results` | Each mathematical result ID mapped to `kind`, `state` and `proof` |
| `tex` | Each local file ID mapped to a pinned `file` and a `bindings` object |
| `expect` | Additional source sites mapped to non-empty lists of required teaching roles |

Only the first two members are required for initial scanning. The
remaining maps default to empty. Each `kind` is `theorem`, `lemma`,
`proposition` or `corollary`. Use the IDs of the specific statement and
proof steps. For example, the following entry in `results` identifies
the supporting lemma in the [board lesson](../examples/ppl/board.ppl).

```json
{
  "CellNecessity": {
    "kind": "lemma",
    "state": "necessary",
    "proof": "same"
  }
}
```

The chapter must register the same source files and revisions. Every
source site must appear in the plan. Every ETO D site needs a definition
step and every A site needs an assumption or evidence step. Each
progression and risk anchor must appear on a step citing its source site.
The scan checks [review files](ppl-risks.md) without adding teaching sites
for their entries.
For example, adding `"eto:board.G2": ["evidence", "apply"]` to `expect`
requires the author both to give the observed rows and to apply a result
to them. Citing the rows only in a question would fail.

Definitions, assumptions, statements and proofs must agree in both
directions across the discovery record, chapter contract and plan.
Each mathematical result requires a distinct statement and proof citing
its mathematical source. The result inventory must cover the whole
registered set, including unnumbered results.

## Cross-check a mathematical companion

In the [synthetic companion](../examples/ppl/board.tex), the first
lemma carries the label `CellNecessity`. Its proof has no label.
Use `"lemma.1": "necessary"` and `"proof.1": "same"` within the
file's `bindings`. Each kind has its own one-based sequence. Locations
include the file, line, environment kind and labels. A label matching a
registered result must agree with the binding. A proof immediately after
a statement, allowing intervening whitespace and comments, must refer
to the same result. Review any separate proof manually against its
declared statement.

The scanner recognises explicit `definition`, `assumption`, `theorem`,
`lemma`, `corollary`, `proposition` and `proof` environments, including
starred forms. It skips ordinary TeX line comments, inline `\verb` and
literal `verbatim`, `Verbatim`, `comment`, `lstlisting` and `minted`
environments. It rejects unmatched or nested mathematical environments.
Every discovered block needs a distinct teaching step of the right kind.
A registered mathematical companion ending in `.tex` must be scanned.
List each included file separately. The scanner does not follow
`\input`, execute macros, resolve conditionals or infer obligations from
ordinary prose. Check customised environments, inline statements and
implicit prerequisites independently. Register up to 64 TeX files with
2 MiB each, 16 MiB combined and 4,096 recognised blocks in total.

A source scan cannot establish whether an argument is sound, whether
its language conveys the intended result or whether the reader has
learnt to use it. The source list and editorial crosswalk themselves
require independent review.

## Share a scanned mathematical companion

Sometimes a second chapter teaches a different passage from the same TeX
file. Its discovery inventory may include a mapping such as
`"shared_tex": {"theory/selection.tex": "actions"}`. The chapter named
`actions` must already have passed discovery and binding checks for that
exact path and SHA-256 under its own `tex` declaration. The second chapter
pins its own source location and must give its own statement and proof for
each local result. Use a proof import when invoking an earlier theorem.

The manuscript check keeps the direct scans of preceding chapters in
memory. It rejects an unknown owner, a stale revision, a second local
scan declared alongside the shared one, a chain of borrowed scans or
an unused entry. A standalone discovery run lacks the earlier chapter
and rejects this inventory. Run the manuscript check to verify it.
