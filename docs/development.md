# Change EAL without losing its execution boundaries

A change to acquisition, assessment or a transport boundary can alter the meaning
of an existing result. Begin with [implementation boundaries](implementation.md)
and the contract owned by the component you intend to change. Keep observations,
source identity, numerical domains and incomplete results explicit in both code
and tests.

The repository uses Rust 1.90.0 and edition 2024. `rust-toolchain.toml` selects the
compiler, rustfmt and Clippy. Normal builds use checked-in generated parser code.
Handwritten crates forbid unsafe Rust. The parser adapter isolates the generated
module's existing context casts.

## Build and check the workspace

Run from the repository root:

```sh
cargo build --release --workspace --locked
cargo build --workspace --bins --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
EAL_MODEL_NATIVE="$PWD/target/debug/eal-mcp" \
  cargo test --workspace --locked --test native_discovery -- --ignored
PATH="$PWD/target/debug:$PATH" sh examples/executable/root-cause/test.sh
```

The discovery checks use scripted proposals and synthetic observations.
The shell example needs `jq`. Neither check requires model weights.

Tests exercise native semantics, exact numeric identity, independent finite
solver definitions, process deadlines, evidence correspondence, durable reuse,
transport admission, packet bounds and recovery. They establish the properties
checked on their declared inputs. Live deployment or model-quality conclusions
require separately identified observations from those systems.

The [manually triggered workflow](../.github/workflows/rust.yml) runs workspace
verification, installed checks and the separate context experiment. Cargo caches
reduce repeated compilation while verification still runs after a cache hit.
Use the installed checks below when a change crosses an executable or transport
boundary.

## Regenerate the parser when the grammar changes

The EAL/4 grammar is [EAL.g4](../grammar/EAL.g4). Regeneration requires Java and
curl. The generator and runtime are pinned in
[antlr4rust.env](../tools/antlr4rust.env).

```sh
sh tools/regenerate-parser.sh --check
sh tools/regenerate-parser.sh
```

Recognition, lexical lowering, composition, validation and assessment have
separate interfaces and tests. Preserve the generated files when a change affects
only runtime behaviour. A grammar change requires regenerated recognisers and
checks of the language's intended meaning.

### Check a pedagogical progression

The [PPL/1 guide](ppl.md) describes the standalone checker and optional
stdio server. The [grammar](../grammar/PPL.g4) uses the entry rule
`document`. The same `--check` command requires a JDK (17 or later) and
Python 3.10 or later. It generates both targets, runs the
[Java tests](../tests/PPLGrammarTest.java) and discovers the
[Python tests](../tests/ppl/). Install Z3 and the Python MCP SDK for the
optional solver and transport checks.

### Check the standalone EJL grammar

[Epistemic Justification Language (EJL/1)](ejl.md) records the background
needed to assess a claim, reasons to accept a proposition and the argument
for relying on it in a decision. The [grammar](../grammar/EJL.g4) uses
`document` as its entry rule. The same `--check` command generates temporary
Rust and Java recognisers and runs [syntax and reference checks](../tests/EJLGrammarTest.java)
on the [resistor example](../examples/ejl/resistor.ejl) and adversarial cases.
It requires a JDK with `javac` (Java 17 or later).

### Check the standalone ETO grammar

The [ETO lexer](../grammar/ETOLexer.g4) and [parser](../grammar/ETOParser.g4)
recognise extended Toulmin outlines. The entry rule is `document`. The EAL/4
CLI and MCP server continue to accept EAL/4 programmes. They do not import
or evaluate outlines.

```text
C₁ The temperature was below the limit at the sampling instant.
    D₁ The limit is 20 °C (def:meter.Limit, eal:meter.Threshold).
    G₁₂ The display showed 18 °C.
    A₁ The absolute error is at most 1 °C.
    W₁ If G₁₂ reports that sample, A₁ bounds the temperature by 19 °C, below the limit (uses:meter.Limit, lean:Meter.bound).
        UC₁ The display may have retained an earlier sample (footnote:hold-time, footnote:sample-age, bib:MeterManual, bib:LabReport).
```

An outline starts with an unindented `C₁`. The ten roles are `C`, `D`, `A`, `G`,
`W`, `B`, `Q`, `R`, `UM` and `UC`. Each label takes a positive Unicode subscript
index without leading zeros. One space separates a label from its proposition.
Each indentation level adds four spaces. The tree preserves indentation and
source order. A consumer can assign each entry to the nearest preceding
entry one level above it.

Each proposition can contain any number of footnotes and bibliography
references in any order. Repeat `footnote:` for each note and `bib:` for
each source. The parser preserves their order on the line. As with `fig:`,
the lexer recognises each prefix as `ANCHOR_TAG` and leaves the key in the prose.
Authors provide the footnote text and bibliography entries separately.
The manuscript tools are responsible for resolving the keys.

Machine references and definition bindings share one optional group before
the final full stop. Place manuscript anchors before this group, for example
`(bib:MeterManual, bib:LabReport) (eal:meter.G12).`
A comma and one space separate adjacent references in the final group.
The parser preserves the order and kind of each reference. It exposes
`def:` as `definitionDeclaration` and `uses:` as `definitionUse`.

| Formal method | Example | Parser alternative |
| --- | --- | --- |
| Alloy | `alloy:meter.staleSample` | `alloyReference` |
| Z3 | `z3:meter.errorBound` | `z3Reference` |
| Assumption-based argumentation (ABA) | `aba:meter.currentSample` | `abaReference` |
| ASPIC+ | `aspic:meter.freshnessAttack` | `aspicReference` |
| Defeasible logic programming (DeLP) | `delp:meter.defence` | `delpReference` |
| Abstract dialectical frameworks (ADFs), including bipolar ADFs | `adf:meter.sharedClock` | `adfReference` |
| Default Justification Logic | `djl:argument.trialTransfer` | `djlReference` |
| Constraint programming | `cp:meter.testSelection` | `cpReference` |
| Lean | `lean:Meter.bound` | `leanReference` |
| Temporal and epistemic model checking (MCMAS) | `mcmas:meter.AtChoice` | `mcmasReference` |
| Assumption mutation testing | `mutation:meter.DropClock` | `mutationReference` |

Use `topic.name` for each method except Lean. The same form applies to
`eal:`, `finite:`, `knowledge:`, `ejl:`, `def:` and `uses:`. A topic matches `[a-z][a-z0-9-]*`.
A name matches `[A-Za-z_][A-Za-z0-9_]*`. Lean takes two or more
dot-separated names. Use lower-case prefixes with no spaces around the colon.
Phrases such as “two uses: testing and repair” and “an alloy: brass” remain prose.

A single entry can refer to several analyses, including distinct targets for
one method. For example, the first Alloy reference below names a case and
the second names a check. The ASPIC+ reference identifies the objection.

```text
C₁ The display may retain an earlier sample (alloy:meter.staleSample, alloy:meter.checkAge, aspic:meter.freshnessAttack).
```

Use `mcmas:` to identify a question about what an agent can distinguish at a
decision point. Use `mutation:` to identify the result of removing, weakening,
reversing or substituting a premise. For example, a later timestamp can
distinguish two histories that looked identical when the engineer had to act.

```text
C₁ The initial reading alone cannot establish freshness (mcmas:meter.AtChoice).
    W₁ The timestamp establishes freshness only if the clocks agree (mutation:meter.DropClock, aspic:meter.freshnessAttack).
    Q₁ The later record distinguishes the histories at review (mcmas:meter.AtReview).
```

Keep the prefix as part of the target identity. A consumer should resolve a
reference against the evidence for that method, revision and source occurrence.
For MCMAS, retain the model, decision point, formula and answer. For mutation,
retain the premise, intervention, control and observed consequence. Either
reference can identify a counterexample. The parser preserves the reference
without determining the result. Existing `finite:` targets retain their original
kind. Migrate one only after checking its evidence and every dependent use.

A `djl:` reference identifies an external analysis of the reasons for a
claim or warrant and the effects of objections. The `knowledge:` alternative
(`knowledgeReference`) identifies a disciplinary concept or learning
prerequisite, such as a concept in an OMDoc module or an sTeX document.

```text
C₁ The trial results support a forecast under comparable conditions.
    W₁ If the delay conditions still hold, earlier delays support the forecast (djl:argument.trialTransfer, knowledge:argument.Comparability).
```

Use `ejl:` (`ejlReference`) for a named proposition in an
[EJL companion](ejl.md#link-an-outline-to-a-companion). Keep the
bibliography and footnotes in their manuscript group.

```text
C₁ A delayed sample can conceal a change (bib:MeterManual, footnote:hold-time) (knowledge:meter.Sample, ejl:meter.Delay).
```

A knowledge reference identifies a concept. The EJL proposition gives
reasons for a statement and specifies the scope of those reasons. Neither
link supplies a premise or declares a definition. Continue to use `def:`
and `uses:` for ETO definitions. Parsing preserves the references without
running a tool or verifying the evidence.

### Check versioned mathematics

Declare a result or definition with `math:` and a premise with `assumption:`.
Use `applies:` and `requires:` with the exact revision, for example
`(applies:actions.Choice@3, requires:actions.Tables@2, requires:actions.Finite@1).`
The [cross-chapter example](eto-mathematics.md) explains how to check
inherited assumptions and compare a declaration with its previous revision.

### Trace engineering questions and risks

Use the same final group for progression and risk references. Each prefix has
its own parser alternative. A question can have several answers and a finding
can contribute to several questions. The outline need not prescribe a fixed
number of questions or a fixed list of engineering stages.

| Reference | Meaning at this entry | Parser alternative |
| --- | --- | --- |
| `problem:board.SelectSquare` | Identify the engineering problem. | `problemReference` |
| `question:board.CommonCommand` | Introduce a named engineering or mathematical question. | `questionReference` |
| `stage:board.Observe` | Identify the engineering activity. | `stageReference` |
| `answers:board.CommonCommand` | Contribute a finding to an earlier question. | `answersReference` |
| `builds:board.G2` | Use an earlier finding at G₂ in the board outline. | `buildsReference` |
| `raises:board.Test` | Point to a further question raised by this finding. | `raisesReference` |
| `bias:H03.06` | Identify a relevant cognitive bias. | `biasReference` |
| `failure:X04` | Identify a possible AI failure mode. | `failureReference` |
| `interaction:I12` | Identify a human–AI or AI–AI interaction. | `interactionReference` |
| `mitigation:M01` | Identify a proposed control. | `mitigationReference` |
| `residual:board.OtherFaults` | Identify a remaining limitation or vulnerability. | `residualReference` |
| `fallacy:RA096` | Test whether the inference treats a disputed premise as established. | `fallacyReference` |
| `risk:circuit.Contact` | Name one possible error at this entry. | `riskDeclaration` |
| `mitigates:circuit.Contact` | Identify the occurrence addressed by this control. | `mitigatesReference` |
| `remains:circuit.Contact` | Identify the occurrence to which this limitation applies. | `remainsReference` |
| `interacts:circuit.Contact` | Link the risk declared here to an earlier occurrence. | `interactsReference` |
| `assessment:circuit.ContactCheck` | Locate the review of this entry. | `assessmentReference` |

See the [worked board outline](../examples/eto/board.eto). In the example a
test suite can miss a short circuit if both the engineer and the assistant
consider only single faults. The annotations identify a possible mechanism.
Checking the mechanism, testing the proposed control and assessing the
remaining exposure require separate evidence.

Use `topic.name` except for `fallacy:`, which requires a catalogue code.
Four other kinds also accept codes directly.
Each `d` below denotes exactly one decimal digit. The lexer preserves leading
zeroes and the parser checks the code family.

| Prefix | Alternative forms | Examples |
| --- | --- | --- |
| `bias:` | `Hdd.dd` | `bias:H03.06` |
| `failure:` | `Fdd.dd` or `Xdd` | `failure:F27.08`, `failure:X04` |
| `interaction:` | `Idd` | `interaction:I12` |
| `mitigation:` | `Mdd` | `mitigation:M01` |
| `fallacy:` | `RAddd` only | `fallacy:RA096` |

`ETOReferences.resolve` checks one ordered collection of outlines.

- A qualified question name has one introduction across the collection.
  An `answers:` link requires a strictly earlier introduction. A `raises:`
  link can point anywhere in the collection, including a later chapter.
  Both return links to the introduction. An unanswered question is permitted.
- For `builds:`, use a topic and an ASCII entry label such as `board.G2`.
  The resolver tries the title map under `board`, then `board.eto`, then
  a unique supplied file with basename `board.eto`. For numbered filenames
  register the topic explicitly, e.g. `Map.of("board", "10-board.eto")`.
  The target must precede the use in source and line order. The look-ahead
  rule for a claim's local definitions does not extend to these links.
- Each `risk:` declares one occurrence in its outline. The resolver returns
  links from `interacts:`, `mitigates:` and `remains:` to earlier declarations
  in that outline. The [circuit example](ppl-risks.md) gives the pairing
  rules and shows how the PPL checker resolves `fallacy:` and `assessment:`
  against a review file.
- Problem, stage, bias, failure, interaction, mitigation and residual keys
  remain available in the parse tree. The consuming application checks them
  against the chosen project and catalogue revision. The resolver produces
  no navigation links for those keys. A key may recur on different lines.
  Repeating the same reference within one group is an error.

An answer link locates a contribution. Assess its sufficiency in the argument
and check separately whether the reader has encountered its prerequisites.
Existing definition, proof and EJL links keep their meanings.

### Follow ETO references

The [Java example](../examples/eto/ETOReferences.java) separates recognition
from resolution. `parse` rejects lexer and parser errors. `resolve` accepts
sources in reading order and returns links with source and destination
labels, files and lines. Lines and source columns start at one. Given the
outline above as `meterText`, the two links from the review lead to
`G₁₂` on line 3 and `D₁` on line 2.

```java
var meter = new ETOReferences.Source("lab/meter.eto", meterText);
var review = new ETOReferences.Source("review.eto",
        "C₁ Meter G12 reports a reading below the limit (uses:meter.Limit).");
var links = ETOReferences.resolve(List.of(meter, review), Map.of(),
        Map.of("Meter", meter.file()));
```

- A `def:` tag declares one name on a D entry. A `uses:` tag normally
  requires an earlier owner. A claim may also introduce an unversioned term defined in
  its own indented subtree, including a nested supporting argument. The
  exception ends at the next entry at the same or a lower indentation
  level, or at the file boundary. It applies to explicit and registered
  owners. A definition must still follow every definition it cites. Registering owners
  after checking each group excludes cycles among definitions. Duplicate
  labels in a file, repeated references in a group, duplicate owners and
  unresolved targets fail resolution.
- The second argument supplies previously registered names, for example
  `Map.of(new ETOReferences.Site("lab/meter.eto", "D1"), "meter.Limit")`.
  An explicit declaration and a registered name at the same site must agree.
  A D entry can name at most one local EAL term. That name identifies an
  encoding. Only a declaration or a register entry establishes ownership.
- The third argument maps single-word titles or filenames to supplied sources.
  `Meter G12`, `Meter G₁₂` and `(meter.eto, G12)` can identify the same entry
  when both names are registered. The qualifier extends across “and” in
  `Meter G₁₂ and G₁₃`. A filename can also match a source name exactly.
  An unqualified `G₁₂` looks up a label within its own file, including a
  later entry. An unqualified `R1` remains prose. The caller supplies the
  titles that distinguish external citations from local mentions.

These links support source navigation. They create no EAL/4 imports,
premises or evidence. Checking the external proof targets and manuscript
anchors remains the responsibility of their respective consumers.

The `--check` command generates temporary Rust and Java recognisers
with the pinned generator. It runs [syntax and navigation tests](../tests/ETOGrammarTest.java)
and [companion checks](../tests/EJLCompanionTest.java) with the Java
runtime in the same JAR. This check needs a JDK with `javac`
(Java 17 or later). Normal Rust builds need no Java toolchain.

## Installed acceptance

`eal-smoke` consolidates the application, coordination and static consumer checks.
Build it with the workspace, then point it at one directory containing the installed
native commands and companions.

```sh
cargo build --workspace --locked
cargo build --locked -p eal-coordination --example coordination_software_worker

target/debug/eal-smoke applications --prefix target/debug
target/debug/eal-smoke coordination --prefix target/debug \
  --worker target/debug/examples/coordination_software_worker

target/debug/eal-smoke consumer \
  --consumer /absolute/path/to/aspic_visualisation/src/domain/aspic.ts \
  --binary target/debug/eal-core --node /absolute/path/to/node
```

Application and coordination checks accept `--workspace DIR`. The directory must
be new or empty. Their synthetic inputs and `smoke-result.json` are retained there,
including on failure. Omit the option to create a uniquely named temporary
workspace. Reports state the original observation time and installed prefix.

### What the installed checks establish

Application acceptance checks all eleven groups across
CLI validation and discovery, durable collection and reuse, model-context
projection, SDK stdio, authenticated HTTP and restricted historical packet
retrieval. HTTP controls check missing and incorrect bearer credentials, foreign
Origin and foreign Host. The bearer check rejects an entire credential-bearing
semantic response and preserves clean results unchanged. Installed operation
contract checks compare every advertised operation through text and SDK calls.
The installed `eal-tool-run` companion must reject an incomplete invocation with
empty stdout. This admission check requires no Docker image. Isolated package
execution has separate tool-runtime tests.

Coordination acceptance executes four complete software-worker runs, two through
the JSON mailbox and two through the native persistent MCP mailbox. It checks
exact retained response bytes and SHA-256, call-bound execution identities,
distinct supervisors, selected source and context, original assessment times,
collection accounting, message consumption, delivery acknowledgements and replay
without repeated calls or executions. An injected SQLite receipt-commit failure
checks that recovery retains an unknown effect after an assessment has persisted.
The subsequent manual assessor disposition retains its exact bytes. A reviewer
command completes the run with null unassessed fields and unchanged acquisition
accounting.

The consumer check pins the TypeScript importer, its JSON details validator and
the downstream schema. It calls `parseAspicView` using the companion checkout's
Ajv dependency. Run `npm ci` in that checkout first. The harness copies the
verified validator beside the importer, resolves the three runtime imports and
adds the JSON import attribute required by Node 24.
Generated native cases include unresolved predicates and unavailable dependencies.
Seven forged graphs and three invalid metadata controls must be rejected.
Rust owns fixture selection, native command execution, independent producer-schema
checks, byte limits and result reporting. The manually triggered Rust workflow
also checks out the pinned companion and runs this import check. See
`eal-smoke --help` for cached views and explicit supervisor options.

### Ownership during verification

Every selected native command receives an explicit environment with `PATH` empty.
Command checks reuse `eal-process-supervisor`, with a 60-second monotonic deadline
and a 16 MiB combined output allowance. The HTTP server guard owns its process
group, independently drains each stream with a 4 MiB ceiling, and bounds the
complete server lifetime to 180 seconds. Startup has a 20-second deadline. Normal
shutdown sends SIGINT and allows five seconds before group cleanup. The HTTP
client bypasses proxies and enforces a five-second request deadline and a 4 MiB
response ceiling. Process ownership is retained through cleanup on failure.

These are deterministic software acceptance checks against synthetic observations.
They exercise local command, transport, persistence and recovery mechanisms.
External provider identity and model-quality studies retain separate evidence
requirements.

Smoke file admission runs before executable discovery or process execution.
Cached view JSON has a 64 MiB allowance; the pinned consumer sources and schema
each have a 4 MiB allowance. These files must be regular and reject leaf aliases. Parent
aliases resolve to a selected canonical parent. Their loaders share the
runtime's bounded, non-blocking regular-file reader on POSIX hosts. The tests
cover FIFOs, ordinary aliases, exact allowances and sparse oversized files.
These checks bound allocation and special-file admission rather than every
possible filesystem stall.


## Keep research measurements separate

The [context experiment](context-experiment.md) is a separate
Rust crate outside production builds and published binaries. Follow its explicit
manifest and execution commands when changing experiment code. Planning
simulations, synthetic rehearsals and live model sessions retain their own
measurement labels and interpretation limits.

Return to the [documentation path](index.md).
