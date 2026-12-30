"""Optional PPL/1 manuscript obligations, distinct from individual lesson steps.

Validate the fixed inquiry against the resolved chapters. A finding can be
carried to a later investigation without making it a general import. Assess
instructional availability on every authored path and again in each proposed
order. None of these checks establishes the truth of a warrant or learning.
"""
from collections import Counter, defaultdict
import re

from core import FINDINGS, identifiers, load_json, phrases, require, same_keys
import discovery


QUESTION = {"disposition", "scope", "basis", "status", "findings", "handoffs"}
STATUS = {"answered", "conditional", "partial", "deferred", "underdetermined",
          "refuted", "reopened", "open"}
BASIS = {"deduction", "stipulation", "simulation", "measurement", "mixed", "open"}
ASSESSMENT = {"ability", "grounds", "warrant", "backing", "qualifier", "rival", "rebuttal"}
SUPPORT = FINDINGS | {"background", "define", "assume", "answer", "procedure", "recall", "revise"}


def load(book, contract, root):
    """The manuscript selects no host path. Both declarations pin the same bytes."""
    if "inquiry" not in book:
        return None
    pin = contract["inquiry"]
    require(isinstance(pin, dict) and pin.get("sha256") == book["inquiry"],
            "PPL_INQUIRY_PIN", "Inquiry declaration and contract digest differ")
    data = load_json(discovery.read_pinned(root, pin).decode("utf-8"))
    require(same_keys(data, {"format", "questions", "capabilities"})
            and data["format"] == "PPL-inquiry/1", "PPL_INQUIRY", "Expected PPL-inquiry/1")
    return data


def _refs(values, events):
    return (isinstance(values, list) and all(isinstance(x, str) and x in events for x in values)
            and len(set(values)) == len(values))


def _questions(records, chapters, events, optional):
    expected = {f"{name}.{q}": f"{name}.{d}" for name, c in chapters.items()
                for q, d in c["requirements"]["questions"].items()}
    require(same_keys(records, expected), "PPL_INQUIRY_COVERAGE", "Cover every chapter question exactly once")
    rank = {chapter: i for i, chapter in enumerate(chapters)}
    links = []
    for q, target in expected.items():
        item = records[q]
        require(same_keys(item, QUESTION) and item["disposition"] == target
                and all(phrases(item[k]) for k in ("basis", "scope", "status"))
                and item["status"] in STATUS and item["basis"] in BASIS
                and isinstance(item["handoffs"], list), "PPL_INQUIRY_QUESTION",
                f"Check the disposition, scope, basis and status of {q}")
        name = q.partition(".")[0]
        end = events[target]
        findings = item["findings"]
        require(_refs(findings, events) and all(
            k in {name + "." + n for n in end["needs"]} and events[k]["role"] in FINDINGS
            and k not in optional for k in findings), "PPL_INQUIRY_FINDING",
            f"Name live, directly required findings for {q}")
        if end["role"] == "answer":
            require(name + "." + end["finding"] in findings, "PPL_INQUIRY_FINDING",
                    f"Missing designated finding for {q}")
        require(item["status"] != "answered" or (end["role"] == "answer" and item["basis"] != "open"),
                "PPL_INQUIRY_STATUS", f"Missing answer or open basis for {q}")
        require(item["status"] != "deferred" or item["handoffs"], "PPL_INQUIRY_HANDOFF",
                f"Deferred question {q} has no later destination")
        seen = set()
        for link in item["handoffs"]:
            require(same_keys(link, {"from", "to", "scope", "purpose"})
                    and all(phrases(x) for x in link.values())
                    and link["scope"] == item["scope"], "PPL_INQUIRY_SCOPE",
                    f"Keep the source scope and explain the later use of {q}")
            a, b = link["from"], link["to"]
            owner, _, local = a.partition(".")
            require(owner == name and a in events and local in chapters[name]["active"]
                    and a not in optional and (a == target or a in findings or
                    events[a]["role"] in {"handoff", "derive", "limit"}),
                    "PPL_INQUIRY_SOURCE", f"Absent, unrelated or expired source {a} for {q}")
            require(b in events and b not in optional and rank[b.partition(".")[0]] > rank[name]
                    and (a, b) not in seen, "PPL_INQUIRY_HANDOFF",
                    f"Use a distinct compulsory event in a later chapter for {q}: {b}")
            text = events[b]["text"]
            require(re.search(r"(?<![\w.-])" + re.escape(a) + r"(?![\w-]|\.\w)", text)
                    and item["scope"] in text, "PPL_INQUIRY_RECEIVER",
                    f"{b} must identify {a} and its scope for {q}")
            seen.add((a, b))
            links.append(dict(question=q, **link))
    return links


def _capabilities(records, chapters, events):
    outcomes = {f"{name}.{item['transfer']}": item["ability"] for name, c in chapters.items()
                for item in c["requirements"]["outcomes"]}
    require(isinstance(records, dict) and records and identifiers(list(records)),
            "PPL_CAPABILITY", "Supply a named capability inventory")
    covered, uses = set(), []
    for name, record in records.items():
        require(same_keys(record, ASSESSMENT | {"assessment", "bundles", "uses"})
                and all(phrases(record[k]) for k in ASSESSMENT)
                and record["rival"] != record["rebuttal"]
                and phrases(record["assessment"]) and record["assessment"] in outcomes,
                "PPL_ASSESSMENT", f"Check the assessment argument and transfer for {name}")
        assessment = record["assessment"]
        if record["ability"] == outcomes[assessment]:
            covered.add(assessment)
        bundles = record["bundles"]
        require(isinstance(bundles, list) and bundles
                and all(_refs(bundle, events) and bundle and all(
                    events[k]["role"] in SUPPORT for k in bundle) for bundle in bundles)
                and len({frozenset(bundle) for bundle in bundles}) == len(bundles),
                "PPL_BUNDLE", f"Supply distinct, nonempty sets of teaching events for {name}")
        require(_refs(record["uses"], events), "PPL_CAPABILITY",
                f"Unknown or repeated reliance on {name}")
        for target in dict.fromkeys([assessment] + record["uses"]):
            uses.append((name, target, bundles))
    require(covered == outcomes.keys(), "PPL_ASSESSMENT_COVERAGE",
            f"Missing assessment argument for {sorted(outcomes.keys() - covered)[:8]}")
    return uses


def _covered(target, alternatives, jumps):
    """Detect a forward path to target skipping a member of every alternative.

    Index i in a mask is set if the path has missed part of bundle i.
    At joins retain distinct masks. Intersecting visited events at a join
    would incorrectly reject two paths that teach different complete bundles.
    All revisions are compulsory, so withdrawals have already been handled
    by the live interval check. Only the optional events can still be missed.
    """
    if any(not bundle for bundle in alternatives):
        return True
    full = (1 << len(alternatives)) - 1
    states = {0}
    incoming = defaultdict(set)
    budget = 262144
    for start, destinations in jumps:
        if start >= target:
            break
        for stop in sorted(k for k in incoming if k <= start):
            states.update(incoming.pop(stop))
        for stop in destinations:
            if stop > target:
                continue
            budget -= len(states) + len(alternatives)
            require(budget >= 0, "PPL_BUDGET", "Too many alternative teaching paths")
            missed = sum(1 << i for i, bundle in enumerate(alternatives)
                         if any(start < x < stop for x in bundle))
            if missed:
                incoming[stop].update(state | missed for state in states)
                if full in incoming[stop]:
                    return False
    return True


class Inquiry:
    def __init__(self, record, chapters):
        events = {name + "." + step["id"]: step for name, chapter in chapters.items()
                  for step in chapter["graph"].steps}
        self.optional = {name + "." + k for name, chapter in chapters.items()
                         for k in chapter["graph"].optional}
        self.expires = {}
        jumps = defaultdict(list)
        positions = {k: i for i, k in enumerate(events)}
        for name, chapter in chapters.items():
            prefix = name + "."
            for revision, gone in chapter["summary"]["expired"].items():
                for k in gone:
                    self.expires.setdefault(prefix + k, prefix + revision)
            for start, stop in chapter["graph"].shortcuts:
                jumps[positions[prefix + start]].append(positions[prefix + stop])
        links = _questions(record["questions"], chapters, events, self.optional)
        self.uses = _capabilities(record["capabilities"], chapters, events)
        self.summary = dict(questions=len(record["questions"]), handoffs=links,
                            statuses=dict(Counter(item["status"] for item in record["questions"].values())),
                            capabilities=len(record["capabilities"]), checks=len(self.uses))
        self.check_order(events, sorted(jumps.items()))

    def check_order(self, order, jumps=()):
        pos = {k: i for i, k in enumerate(order)}
        budget = 1_000_000
        for name, target, bundles in self.uses:
            if target not in pos and target in self.optional:
                continue
            require(target in pos, "PPL_CAPABILITY", f"Missing use of {name} at {target}")
            due = pos[target]
            viable = []
            for bundle in bundles:
                budget -= len(bundle)
                require(budget >= 0, "PPL_BUDGET", "Too many capability prerequisites")
                if all(k in pos and pos[k] < due and
                       (k not in self.expires or due <= pos[self.expires[k]]) for k in bundle):
                    viable.append([pos[k] for k in bundle if k in self.optional])
            require(viable and _covered(due, viable, jumps), "PPL_CAPABILITY_ROUTE",
                    f"A route reaches {target} without a complete active bundle for {name}")

