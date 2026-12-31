"""Pure checks on the PPL/1 lowering and a separately fixed teaching contract."""
from dataclasses import dataclass
import hashlib
import json
import re

ID = re.compile(r"[A-Za-z][A-Za-z0-9_-]*")
SHA = re.compile(r"[0-9a-f]{64}")
FIELDS = {
    **dict.fromkeys("problem question recall background derive demonstrate conclude".split(), ""),
    "define": "term components scope",
    "assume": "scope", "evidence": "scope",
    "state": "result", "prove": "result",
    "procedure": "inputs obtain operation warrant output stop remedy",
    "apply": "result premises scope status",
    "challenge": "mechanism rival discriminator actors status",
    "mitigate": "challenge control justification cost residual",
    "revise": "withdraw", "compare": "history boundary",
    "answer": "question finding",
    "limit": "impact reopening", "exercise": "criterion",
    "handoff": "topic scope partner", "receive": "topic scope partner",
    "transfer": "worked task context solution rubric fatal status",
}
BOUND = set("term components scope result premises withdraw history topic partner question "
            "finding challenge worked status".split())
FINDINGS = set("apply demonstrate derive prove evidence mitigate".split())
GENERAL = set("define background assume state prove".split())
HEADER = set("format plan revision audience units before_theory imports documents obligations "
             "questions outcomes editions".split())


class Problem(ValueError):
    def __init__(self, code, message, site=None):
        super().__init__(message)
        self.issue = {"code": code, "message": message}
        if site:
            self.issue.update(step=site["id"], line=site["line"], column=site["column"])


def require(ok, code, message, site=None):
    if not ok:
        raise Problem(code, message, site)


def phrases(value):
    return isinstance(value, str) and bool(value.strip()) and value.strip() != "-"


def resolved(value):
    """Reject placeholders and explicit defeaters of a claimed binding.

    This is a diagnostic for the binding field, not a natural-language
    entailment or reliability test. Lifetimes and scope remain separate.
    """
    return (phrases(value) and any(c.isalnum() for c in value)
            and not re.search(r"(?i)\b(?:unresolved|expired|withdrawn|unsupported|"
                              r"tbd|todo|placeholder|stale|unbound|unknown|no evidence)\b", value)
            and not re.fullmatch(r"(?i)(?:n/?a|none|null|missing|pending|open|unavailable|invalid)[.! ]*",
                                 value.strip()))


def identifiers(values):
    return (isinstance(values, list) and all(isinstance(v, str) and ID.fullmatch(v) for v in values)
            and len(values) == len(set(values)))


def same_keys(obj, required):
    return isinstance(obj, dict) and set(obj) == set(required)


def load_json(raw):
    def unique(pairs):
        obj = dict(pairs)
        require(len(obj) == len(pairs), "PPL_JSON", "Duplicate JSON member")
        return obj

    def invalid(value):
        raise Problem("PPL_JSON", f"Invalid number {value}")

    return json.loads(raw, object_pairs_hook=unique, parse_constant=invalid)


def fingerprint(value):
    data = json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"), allow_nan=False)
    return hashlib.sha256(data.encode()).hexdigest()


def plan_digest(plan):
    # Whitespace, comments and source positions do not change teaching content.
    steps = [{k: v for k, v in s.items() if k not in {"line", "column"}} for s in plan["steps"]]
    return fingerprint(dict(plan, steps=steps))


@dataclass(frozen=True)
class Graph:
    steps: list
    imports: set
    optional: set
    shortcuts: list

    def args(self):
        return self.steps, self.imports, self.optional, self.shortcuts


def shape(contract, plan):
    c = contract
    require(isinstance(c, dict) and HEADER <= c.keys() <= HEADER | {"proof_exports", "proof_imports"}
            and isinstance(c.get("proof_imports", {}), dict) and c["format"] == "PPL-requirements/1"
            and plan["version"] == "PPL/1" and c["plan"] == plan["plan"]
            and phrases(c["audience"]) and phrases(c["revision"]),
            "PPL_CONTRACT", "Wrong contract type, plan, revision or audience")
    require(plan["contract"] == fingerprint(c), "PPL_DIGEST",
            "Requirements changed. Review the contract before changing the plan fingerprint")
    units, before, imports = c["units"], c["before_theory"], c["imports"]
    require(identifiers(units) and units and plan["units"] == units and identifiers(before)
            and before == units[:len(before)], "PPL_UNITS", "Wrong or repeated unit, or missing introductory unit")
    require(identifiers(c["editions"]) and c["editions"], "PPL_EDITIONS", "Name the intended editions")
    require(isinstance(imports, dict) and identifiers(list(imports)) and all(map(phrases, imports.values())),
            "PPL_IMPORT", "Every import needs its earlier owner or entry assumption")
    steps, ob = plan["steps"], c["obligations"]
    require(0 < len(steps) <= 1024 and len(plan["shortcuts"]) <= 1024 and len(imports) <= 1024,
            "PPL_BUDGET", "Exceeded the finite plan budget")
    index = {}
    for i, s in enumerate(steps):
        name = s["id"]
        require(name not in index and name not in imports, "PPL_DUPLICATE",
                f"Duplicate event or shadowed import {name}", s)
        index[name] = i
    require(isinstance(ob, dict) and ob.keys() == index.keys(), "PPL_INVENTORY",
            f"Missing or unexpected obligations {sorted(set(index) ^ set(ob)) if isinstance(ob, dict) else ''}")
    require(steps[0]["role"] == "problem" and steps[-1]["role"] == "conclude",
            "PPL_ENDS", "Begin with a problem and finish with a conclusion")
    optional = set()
    for name, i in index.items():
        s, spec = steps[i], ob[name]
        role = s["role"]
        fields = set(FIELDS[role].split())
        expected = {"unit", "role", "requires", "sources"} | (fields & BOUND)
        require(isinstance(spec, dict) and expected <= spec.keys() <= expected | {"anchors", "optional"},
                "PPL_OBLIGATION", f"Invalid requirement fields for {name}", s)
        require(s["unit"] == spec["unit"] and role == spec["role"] and phrases(s["text"]),
                "PPL_ROLE", "Changed unit or role, or empty event text", s)
        common = {"id", "role", "text", "unit", "line", "column", "needs", "sources"}
        require(common | fields <= s.keys() <= common | fields | {"anchors"},
                "PPL_FIELDS", f"{role} requires needs, sources and {sorted(fields)} with optional anchors", s)
        require(all(phrases(s[k]) for k in fields - {"components", "history", "withdraw", "premises", "rubric"}),
                "PPL_TEXT", f"Empty {role} field", s)
        for k in (fields & BOUND) - {"premises"}:
            require(s[k] == spec[k], "PPL_BINDING", f"{k} differs from the contract", s)
        for k in ("sources", "anchors"):
            actual = s.get(k, [])
            require(isinstance(actual, list) and all(map(phrases, actual))
                    and len(set(actual)) == len(actual) and actual == spec.get(k, [])
                    and (k != "sources" or actual), "PPL_BINDING", f"Check {k} against the contract", s)
        require(type(spec.get("optional", False)) is bool, "PPL_OPTIONAL", "Optional must be Boolean", s)
        if spec.get("optional"):
            require(role in {"exercise", "recall"}, "PPL_OPTIONAL", "Only recalls and exercises may be skipped", s)
            optional.add(name)
        require(identifiers(s["needs"]) and identifiers(spec["requires"])
                and set(spec["requires"]) <= set(s["needs"]), "PPL_NEEDS", "Lost or duplicate prerequisite", s)
        for dep in s["needs"]:
            require(dep in index or dep in imports, "PPL_UNKNOWN", f"Unknown prerequisite {dep}", s)
            require(index.get(dep, -1) < i, "PPL_ORDER", f"{dep} must precede {name} on the main route", s)
        require(role != "problem" or set(s["needs"]) <= imports.keys(), "PPL_OPENING",
                "The motivating problem may rely only on entry knowledge", s)
        require(s["unit"] not in before or role not in {"state", "prove"},
                "PPL_PRELUDE", "Premature mathematical development", s)
    edges = set()
    for start, end in plan["shortcuts"]:
        require(start in index and end in index and index[start]+1 < index[end] and (start, end) not in edges,
                "PPL_SHORTCUT", f"Unknown, repeated or non-forward shortcut {start} to {end}")
        edges.add((start, end))
    return Graph(steps, set(imports), optional, plan["shortcuts"])


def semantics(c, graph):
    """Resolve named roles and proof obligations before analysing possible paths."""
    by = {s["id"]: s for s in graph.steps}
    imported = graph.imports
    terms = set(imported)
    general = set(imported)
    states, proofs = {}, {}
    questions, answers, transfers = set(), set(), set()
    challenges, controlled = set(), set()
    local_inputs, conditional, prompts = {}, set(), set()

    def normalise(text):
        return " ".join(text.casefold().split())

    def kind(k):
        return by[k]["role"] if k in by else "import" if k in imported else None

    for s in graph.steps:
        k, r, needs = s["id"], s["role"], set(s["needs"])

        def check(test, code, message):
            require(test, "PPL_" + code, message, s)

        # Guard against relabelling a conditional result as a measured fact
        # through intermediate findings. A revision records a change only.
        local_inputs[k] = set()
        if r != "revise":
            for n in needs:
                local_inputs[k].update(local_inputs.get(n, ()))
            if needs & conditional:
                conditional.add(k)
        if r in {"assume", "evidence"} and s["scope"] != "general":
            local_inputs[k].add(k)
        for n in sorted(needs):
            if kind(n) == "exercise":
                check(r in {"exercise", "limit", "compare", "conclude"}, "OPEN",
                      "An exercise supplies no premise")
            if kind(n) == "challenge":
                check(r == "mitigate" and s["challenge"] == n, "OPEN",
                      "A hypothetical failure requires a mitigation")
            if kind(n) == "state":
                check(r == "prove" and s["result"] == by[n]["result"], "BARE_STATEMENT",
                      f"{n} announces a result. Require its proof before use")
            if kind(n) in {"question", "exercise", "limit", "handoff", "compare"}:
                check(r in {"question", "answer", "limit", "exercise", "handoff", "receive",
                            "compare", "conclude", "challenge"}, "OPEN",
                      f"{n} cannot justify this use")
        if r in {"assume", "background"} and s.get("scope", "general") == "general":
            check(needs <= general, "SCOPE", "Local input to general background or assumption")
        if r == "define":
            check(s["scope"] != "general" or needs <= general, "SCOPE", "Local input to a general definition")
            check(s["term"] not in terms, "TERM", "A term can have only one owner")
            parts = s["components"]
            check(identifiers(parts) and set(parts) <= needs
                  and all(kind(x) in {"define", "import"} for x in parts),
                  "COMPONENT", "Each constituent must be an earlier definition or import and be required")
            terms.add(s["term"])
        if r in GENERAL and s.get("scope", "general") == "general" and needs <= general:
            general.add(k)
        if r in {"state", "prove"}:
            check(k in general, "SCOPE", "General mathematics depends on local evidence or an application")
            result = s["result"]
            table = states if r == "state" else proofs
            check(result not in table, "RESULT", f"Duplicate {r} for {result}")
            table[result] = k
            if r == "prove":
                check(states.get(result) in needs, "PROOF", "A proof must use its own prior statement")
        if r == "apply":
            prior = s["result"] in c.get("proof_imports", {})
            check((s["result"] if prior else proofs.get(s["result"])) in needs,
                  "PROOF", "Require the proof of the applied result")
            bases = s["premises"]
            required = c["obligations"][k]["premises"]
            check(identifiers(required) and required and same_keys(bases, required)
                  and set(required) <= needs, "PREMISE", "Bind each declared local premise exactly once")
            direct = {n for n in needs if kind(n) in {"assume", "evidence"}}
            check(direct | local_inputs[k] <= bases.keys(), "PREMISE",
                  "Bind the local premises inherited through earlier findings")
            check(s["scope"] != "general" and s["status"] in {"conditional", "supported"}, "SCOPE",
                  "Specify local scope and the status conditional or supported")
            if s["status"] == "conditional":
                conditional.add(k)
            else:
                check(k not in conditional, "CONDITIONAL", "Inherited a conditional result")
            for n, value in bases.items():
                mode, sep, why = value.partition(":")
                check(kind(n) in {"assume", "evidence", "derive", "prove", "import"}
                      and mode in {"stipulated", "simulation", "measured", "cited", "derived", "open"}
                      and sep and phrases(why), "BASIS", f"Give a typed basis and reason for {n}")
                if s["status"] == "supported":
                    check(mode not in {"stipulated", "simulation", "open"}, "CONDITIONAL",
                          f"{mode} cannot establish physical use")
                    check(resolved(why)
                          and ((mode in {"measured", "cited"} and kind(n) == "evidence")
                               or (mode == "derived" and kind(n) in {"derive", "prove"})),
                          "BASIS", f"Identify current evidence or a derivation for {n}")

        if r == "question":
            questions.add(k)
        if r == "answer":
            answers.add(k)
            check(s["question"] in needs and kind(s["question"]) == "question"
                  and s["finding"] in needs and kind(s["finding"]) in FINDINGS,
                  "ANSWER", "Name and require a question and a distinct supporting finding")
        if r in {"handoff", "receive"}:
            peer = by.get(s["partner"])
            other = "handoff" if r == "receive" else "receive"
            check(peer and peer["role"] == other and peer.get("partner") == k
                  and peer["unit"] != s["unit"] and peer.get("topic") == s["topic"]
                  and peer.get("scope") == s["scope"], "HANDOFF", "Unmatched cross-unit topic, scope or partner")
            if r == "receive":
                check({n for n in needs if kind(n) == "handoff"} == {peer["id"]},
                      "HANDOFF", "Receive the named earlier handoff")
        if r == "challenge":
            challenges.add(k)
            check(s["status"] == "hypothesis" and s["rival"] != s["mechanism"],
                  "RISK", "Supply a distinct rival and retain hypothetical status")
        if r == "mitigate":
            check(s["challenge"] in challenges & needs, "CONTROL", "Require the specific earlier challenge")
            controlled.add(s["challenge"])
        if r == "revise":
            drop = s["withdraw"]
            check(identifiers(drop) and drop and set(drop) <= needs and
                  all(kind(x) in {"assume", "evidence", "apply", "derive", "answer", "import"} for x in drop),
                  "WITHDRAW", "Withdraw a live premise or scoped result, never the general proof")
        if r == "compare":
            old = s["history"]
            check(identifiers(old) and old and set(old) <= by.keys() and not set(old) & needs,
                  "HISTORY", "Separate historical references from active needs")
        if r == "transfer":
            transfers.add(k)
            check(s["worked"] in needs and kind(s["worked"]) in {"apply", "demonstrate", "derive", "prove"}
                  and normalise(s["task"]) not in prompts and s["status"] == "designed",
                  "TRANSFER", "Require a worked event and a different designed task")
            prompts.add(normalise(s["task"]))
        prompts.add(normalise(s["text"]))
    require(set(states) == set(proofs), "PPL_PROOF", "Every statement needs a matching proof event")
    require(challenges == controlled, "PPL_CONTROL", f"Uncontrolled challenges {sorted(challenges-controlled)}")
    qmap = c["questions"]
    require(questions and same_keys(qmap, questions), "PPL_QUESTION", "Check every question against the inventory")
    for q, end in qmap.items():
        require(isinstance(end, str) and kind(end) in {"answer", "limit", "exercise"} and
                end not in graph.optional and q in by[end]["needs"] and by[end].get("question", q) == q,
                "PPL_DISPOSITION", f"Question {q} needs its own disposition", by[q])
    require(len(set(qmap.values())) == len(qmap), "PPL_DISPOSITION", "Provide a separate disposition per question")
    require(answers <= set(qmap.values()), "PPL_ANSWER", "An answer lacks an assigned question")
    require(isinstance(c["outcomes"], list) and c["outcomes"], "PPL_OUTCOME", "Supply an assessment")
    assigned = set()
    for outcome in c["outcomes"]:
        require(same_keys(outcome, {"worked", "transfer", "criteria", "ability"})
                and phrases(outcome["ability"]) and identifiers(outcome["criteria"]) and outcome["criteria"]
                and isinstance(outcome["transfer"], str) and outcome["transfer"] in transfers - assigned,
                "PPL_OUTCOME", "Check ability, unique transfer task and criteria")
        event = by[outcome["transfer"]]
        require(event["worked"] == outcome["worked"] and same_keys(event["rubric"], outcome["criteria"])
                and all(map(phrases, event["rubric"].values())), "PPL_RUBRIC", "Unmatched worked case or rubric", event)
        assigned.add(event["id"])
    require(assigned == transfers, "PPL_OUTCOME", "Unassigned transfer task")
    symbols = {"proofs": proofs, "statements": states, "questions": qmap, "terms": sorted(terms-imported)}
    if "proof_imports" in c or "proof_exports" in c:
        import proof_links
        proof_links.local(c, graph, proofs, states)
        symbols["proof_imports"] = list(c.get("proof_imports", {}))
    return symbols
