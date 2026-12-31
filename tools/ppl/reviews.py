"""Resolve the tests and assessments attached to exact ETO occurrences."""
from collections import defaultdict
import re

from core import phrases, require, same_keys


def _assessment(record, label, anchors, checked, ref):
    """A finding about one premise or control cannot stand in for another."""
    targets = {a.split(":", 1)[1] for a in anchors
               if a.partition(":")[0] in {"risk", "mitigates", "remains"}}
    require(len(targets) <= 1, "PPL_ASSESSMENT", f"Ambiguous risk for {ref}")
    status = record.get("status") if isinstance(record, dict) else None
    control = any(a.startswith("mitigates:") for a in anchors)
    allowed = ("open", "proposed", "evaluated") if control else ("open", "hypothesis", "observed", "refuted")
    require(status in allowed, "PPL_ASSESSMENT", f"Expected one of {allowed} for {ref}")
    fields = {"site", "risk", "status", "basis"}
    evidence = status in ("observed", "refuted", "evaluated")
    require(same_keys(record, fields | ({"evidence"} if evidence else set()))
            and record["site"] == label and record["risk"] == next(iter(targets), None)
            and phrases(record["basis"]), "PPL_ASSESSMENT",
            f"Match the site, risk, basis and evidence for {ref}")
    if evidence:
        source = record["evidence"]
        require(same_keys(source, {"file", "marker"}) and phrases(source["marker"]),
                "PPL_ASSESSMENT", f"Supply an evidence file and locator for {ref}")
        text = checked(source["file"], ref).decode("utf-8")
        require(text.count(source["marker"]) == 1, "PPL_ASSESSMENT",
                f"Evidence locator must occur exactly once for {ref}")


def check(index, reviews, checked):
    """Review files are pinned inputs, never extra teaching steps."""
    uses = defaultdict(dict)
    for site, anchors in index.items():
        if not site.startswith("eto:"):
            continue
        topic, label = site[4:].split(".", 1)
        for anchor in anchors:
            kind, target = anchor.split(":", 1)
            if kind in ("risk", "assessment"):
                require(target.startswith(topic + "."), "PPL_REVIEW",
                        f"{anchor} outside {topic} at {site}")
            if kind == "assessment":
                require(anchor not in uses[topic], "PPL_ASSESSMENT",
                        f"One site must own {anchor}")
            if kind in ("assessment", "fallacy"):
                uses[topic][anchor] = (label, anchors)

    require(uses.keys() == reviews.keys(), "PPL_REVIEW",
            f"Missing or unused review documents {sorted(uses.keys() ^ reviews.keys())[:8]}")
    for topic, records in reviews.items():
        require(same_keys(records, {"format", "fallacies", "assessments"})
                and records["format"] == "PPL-risk-review/1"
                and isinstance(records["fallacies"], dict)
                and isinstance(records["assessments"], dict),
                "PPL_REVIEW", f"Expected PPL-risk-review/1 for {topic}")
        tests = records["fallacies"]
        findings = records["assessments"]
        expected = {f"fallacy:{k}" for k in tests} | {f"assessment:{topic}.{k}" for k in findings}
        require(uses[topic].keys() == expected, "PPL_REVIEW",
                f"Missing or unused review entries {sorted(uses[topic].keys() ^ expected)[:8]}")
        for code, description in tests.items():
            require(re.fullmatch(r"RA[0-9]{3}", code) and phrases(description),
                    "PPL_REVIEW", f"Name the inference test for {code}")
        for key, record in findings.items():
            ref = f"assessment:{topic}.{key}"
            label, anchors = uses[topic][ref]
            _assessment(record, label, anchors, checked, ref)
