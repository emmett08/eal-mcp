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
