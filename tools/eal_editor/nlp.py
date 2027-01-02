"""Extract sentence and word spans in code points of each supplied paragraph.

Run `python -m eal_editor.nlp --download` once to provision Stanza. Extraction
uses local files only. A missing model must never change the selected backend.
"""

import re
from functools import lru_cache


PROCESSORS = {
    "tokenize": "ewt", "mwt": "ewt", "pos": "ewt_nocharlm",
    "lemma": "ewt_nocharlm", "depparse": "ewt_nocharlm",
}


@lru_cache(maxsize=1)
def _pipeline():
    try:
        import stanza
        return stanza.Pipeline("en", package=None, processors=PROCESSORS.copy(),
                               download_method=None, use_gpu=False, verbose=False)
    except (ImportError, OSError) as exc:
        raise RuntimeError(
            "Install Stanza and run python -m eal_editor.nlp --download "
            "in the same environment, or select the limited nltk backend."
        ) from exc


@lru_cache(maxsize=1)
def _tokenisers():
    from nltk.tokenize import PunktSentenceTokenizer, TreebankWordTokenizer
    from nltk.tokenize.punkt import PunktParameters

    params = PunktParameters()
    params.abbrev_types.update({"dr", "mr", "mrs", "prof", "e.g", "i.e", "fig", "eq"})
    return PunktSentenceTokenizer(params), TreebankWordTokenizer()


def _nltk(text):
    # Use untrained, local tokenisers. No inferred part of speech or dependency.
    sentences, words = _tokenisers()
    result = []
    # Punkt treats a single unit symbol after a value as a person's initial.
    # Mask the symbol for sentence splitting only. Its source offset is unchanged.
    masked = re.sub(r"(?<=\d)[ \t\u00a0\u202f]*[^\W\d_](?=\.\s+[A-Z])",
                    lambda m: m.group()[:-1] + "1", text)
    for start, end in sentences.span_tokenize(masked):
        while start < end and text[start].isspace():
            start += 1
        tokens = [
            dict(text=text[start+i:start+j], start=start+i, end=start+j,
                 lemma=None, upos=None, head=None, deprel=None)
            for i, j in words.span_tokenize(text[start:end])
        ]
        if tokens:
            result.append(dict(text=text[start:end], start=start, end=end, tokens=tokens,
                               backend="nltk", coverage="tokens"))
    return result


def _stanza(text, doc):
    result = []
    cursor = 0
    for sentence in doc.sentences:
        start = sentence.tokens[0].start_char
        end = sentence.tokens[-1].end_char
        if not cursor <= start < end <= len(text) or text[cursor:start].strip():
            raise ValueError("Stanza sentence spans do not cover the supplied source")
        tokens = []
        for word in sentence.words:
            i, j = word.start_char, word.end_char
            shared = i is None or j is None
            if shared:
                # A normalised expansion may have no independent source span.
                # Retain the original token and flag it as indivisible for edits.
                i, j = word.parent.start_char, word.parent.end_char
            if not start <= i < j <= end:
                raise ValueError("Stanza word span exceeds sentence bounds")
            tokens.append(dict(text=text[i:j], start=i, end=j, lemma=word.lemma,
                               upos=word.upos, head=word.head, deprel=word.deprel,
                               shared_span=shared))
        result.append(dict(text=text[start:end], start=start, end=end, tokens=tokens,
                           backend="stanza", coverage="dependencies"))
        cursor = end
    if text[cursor:].strip():
        raise ValueError("Stanza omitted source text")
    return result


def extract_many(texts: list[str], backend: str = "stanza") -> list[list[dict]]:
    """Return a list per paragraph. Heads are one-based within each sentence.

    Stanza marks the root with 0. The limited NLTK profile sets all grammatical
    fields to None. Character spans are half open and relative to the paragraph.
    """
    if backend == "nltk":
        return [_nltk(text) for text in texts]
    if backend != "stanza":
        raise ValueError(f"Unknown NLP backend {backend!r}")
    result = [[] for _ in texts]
    indices = [i for i, text in enumerate(texts) if text.strip()]
    if indices:
        docs = _pipeline().stream((texts[i] for i in indices), batch_size=32)
        for i, doc in zip(indices, docs, strict=True):
            result[i] = _stanza(texts[i], doc)
    return result


def extract(text: str, backend: str = "stanza") -> list[dict]:
    return extract_many([text], backend)[0]


if __name__ == "__main__":
    import argparse
    import json
    import sys

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--download", action="store_true", help="Install English EWT models")
    parser.add_argument("--backend", choices=["stanza", "nltk"], default="stanza")
    args = parser.parse_args()
    if args.download:
        import stanza
        stanza.download("en", package=None, processors=PROCESSORS.copy())
    else:
        print(json.dumps(extract(sys.stdin.read(), args.backend), ensure_ascii=False))
