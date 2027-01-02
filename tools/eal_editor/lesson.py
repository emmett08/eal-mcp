"""Bind an intentional example, diagnosis and immediate repair to reviewed language."""
import re

from . import nlp, repair, rules


def _count(phrase, text):
    return len(re.findall(r"(?<!\w)" + re.escape(phrase) + r"(?!\w)", text))


def sentences(text):
    return [text[s["start"]:s["end"]] for s in nlp.extract(text, "nltk")]


def verify(req, proposal, lesson, contract=None):
    """Check a separately reviewed interpretation and all of its sentence spans.

    Each link identifies the original cue, the reading to reject in the
    diagnosis and its replacement in the first corrective sentence. The
    remaining sentences explain the consequences. Use an independent
    contract when the contrast has a Boolean reconstruction.
    """
    repair.validate(req, proposal)
    repair._require(proposal["mode"] == "teach", "A lesson requires an exhibited example")
    repair._record(lesson, {"code", "cue", "reading", "replacement", "consequence",
                            "diagnosis", "correction", "warrant"}, "lesson")
    repair._require(lesson["code"] == req["code"], "Diagnosis belongs to another defect")
    for key in ("cue", "reading", "replacement", "consequence", "warrant"):
        repair._words(lesson[key], key, 5 if key == "warrant" else 1)
    for key in ("diagnosis", "correction"):
        spans = sentences(proposal[key])
        repair._require(spans and spans == lesson[key] and
                        all(repair._STOP.search(s) for s in spans),
                        "Reassess the full sequence of " + key + " sentences")
    cue, wrong, right = [lesson[k].casefold() for k in ("cue", "reading", "replacement")]
    repair._require(len({cue, wrong, right}) == 3, "Separate the cue and the two interpretations")
    diagnostic = lesson["diagnosis"][0].casefold()
    first = lesson["correction"][0].casefold()
    last = lesson["correction"][-1].casefold()
    repair._require(_count(cue, req["target"].casefold()) == 1 and
                    _count(cue, diagnostic) == 1 and _count(wrong, diagnostic),
                    "Link the diagnosis to one expression in the quotation and its rejected reading")
    repair._require(_count(right, first) and not _count(wrong, first) and
                    _count(lesson["consequence"].casefold(), last),
                    "State the repair immediately and retain its consequence")
    if contract is None:
        return
    repair._require(isinstance(contract, dict) and
                    {"meaning", "defective", "expected", "actual"} <= contract.keys(),
                    "Supply the two readings and the intended formula")
    repair._words(contract["meaning"], "interpretation of the atoms", 5)
    scope = contract.get("assumptions", [])
    actual = rules.prove(req["site"], contract["expected"], contract["actual"], scope,
                         contract.get("actual_assumptions"))
    contrast = rules.prove(req["site"], contract["expected"], contract["defective"], scope)
    repair._require(not actual and [r["code"] for r in contrast] == ["PROOF_CHANGED"],
                    "Show a counterexample to the rejected reading and preserve the intended claim")
