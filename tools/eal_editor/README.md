# Editorial checks

This optional Python tool runs outside the EAL language core. It leaves the grammar and the Rust parser unchanged. A manuscript supplies the vocabulary, evidential registers, claim records, source locations and presentation rules.

## Set up from the repository root

Use Python 3.12. The small test suite runs with local tokenisation and no model download.

```sh
python3 -m venv .venv-editor
. .venv-editor/bin/activate
export PYTHONPATH="$PWD/tools"
python -m pip install -r tools/eal_editor/requirements.txt
python -m unittest discover -s tools/eal_editor
```

For the English dependency parser on Linux with a CPU, install the following additional packages. Download the models once. Extraction makes no network request.

```sh
python -m pip install --index-url https://download.pytorch.org/whl/cpu torch==2.8.0+cpu
python -m pip install stanza==1.11.1
python -m eal_editor.nlp --download
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
EAL_STANZA_TEST=1 python -m unittest discover -s tools/eal_editor
echo 'The engineer inferred the resistance.' | python -m eal_editor.nlp
```

## Integrate a manuscript

1. Pass individual paragraphs to `nlp.extract_many`. The return value preserves sentence and token offsets in Unicode code points. Stanza supplies Universal Dependencies. NLTK supplies boundaries only. A parser judgement remains open to correction.
2. Call `rules.check` with rows keyed by the template names in [rules.clp](rules.clp). One call represents one revision. Give every occurrence a distinct site and each teaching note its own key. Count sentence positions within paragraphs. Include rendered page facts for each edition. Only supplied facts are checked.
3. Use `rules.prove` to test a Boolean reconstruction against the intended meaning. Check the proposed interpretation of each atom separately. A counterexample to `and(a,b)` versus `or(a,b)` identifies a difference in quantification. Equivalence of formal expressions alone cannot establish that a sentence expresses them.
4. Bind each proposal to the unchanged source through `repair.request`. Include the revision and context digest in the site when several files determine the intended claim. Either export `repair.prompt` or call `repair.invoke` with an explicit argument vector for a trusted JSON adapter. The subprocess receives the selected text and has the invoking user's privileges. Keep approval separate from this process.
5. Supply the proposal and a distinct review record to `repair.apply`. Choose `teach` for a quotation, diagnostic note and immediate correction, or `replace` for the correction alone. Each repair and note must survive fresh checks. The digest checks content integrity. Reviewer names alone cannot establish independence.
6. Use `repair.affected` with both old and new dependency edges when edits can change the graph. Run `repair.iterate` with a finite budget and retain any unresolved findings. Exhausted budgets, repeated states and stalls require further review.

The test files contain executable examples for each interface. No command contacts a language model by default.

## Check complete inventories

Use `typed.check_claims` when the caller can identify the required derivations independently of the proposed records. Pass the predicate registers, expected predicates, branches, ordered parent IDs, guard statuses, quantifiers and representation layers. The first parent provides the source status. Each further parent supplies an independently required premise. The checker tests parent identities, witness scope, argument names, grounds, results and layer bindings. The manuscript adapter must resolve locators and verify the words at each one. See [test_typed.py](test_typed.py) for the schemas and omission tests.

For `typed.check_definitions`, supply an independent mapping from terms to owners and a list of immediate prerequisites for each composite. Give each local declaration a rank earlier than its use. A cycle or an equal rank prevents a successful check. A missing row in an extract cannot remove its obligation from the independent inventory.

## Preserve mathematical claims

`repair.validate` protects literal TeX, recognised quantities, plain relation operands and their order. It rejects a change of SI prefix, even when the digits remain unchanged. Compare a proposed mathematical reformulation separately.

```python
from eal_editor.mathematics import verify_equivalence
verify_equivalence("P=I²R", "R*I*I=P", {"P":"W", "I":"A", "R":"Ω"})
verify_equivalence("6 kΩ", "6000 Ω", {})
```

The grammar accepts real quantities, parentheses, sums, products, division, integer powers from one to four and single comparisons. Use explicit multiplication to avoid ambiguity. The solver checks dimensions, exact SI scale factors, equality of domains and equivalence on that domain. A change that excludes zero current fails the domain check. Unsupported input, undecided proofs and empty domains raise an error. The grammar covers a subset of SI units. Interpretations of unmarked prose still require review.

## Check a teaching example and its revision

Use `lesson.verify` with an independently reviewed link between the source cue, the interpretation described in the note, the phrase that corrects it and the consequence. Supply the full ordered sentence lists and the warrant. The first corrective sentence must contain the repair. The final one must express the consequence. An optional Boolean contract checks that the rejected reading has a counterexample and that the corrected claim and its premises agree with the intended formulation. [test_lesson.py](test_lesson.py) includes an example. The compositor can place a Markdown footnote reference or a registered TeX `\nt` command after the exact quotation.

`reassessment.run` invokes an explicitly selected writer and separate reviewer with JSON on standard input and output. `reassessment.assess` reviews an existing proposal. The reviewer receives an argument reconstruction schema and the exact proposal, paragraph and consumer context. Use `review_prompt` to export the same request for offline review. Check the returned record with `validate` before replay. Rejecting a proposal supplies the author with the outstanding findings. A repeated state, exhausted budget, malformed response or timeout supplies no approval. A successful decision covers only its bound revision and context.

The adapter runs with the caller's privileges on POSIX. Each direction has a limit of 256 KiB, with a default timeout of 60 seconds per process. The caller selects trusted executables and decides which text may leave the machine. Separate executable arguments and distinct declared identities cannot prove that the models reason independently. Automated tests use deterministic JSON adapters. No language model credentials or network service are required.

The [editorial workflow](../../.github/workflows/editorial.yml) runs the offline tests on pushes that change the package or workflow. Manual dispatch adds the English EWT parser test. The Rust workflow remains separate.
