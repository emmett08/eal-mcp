"""Teaching precedence is independent of entailment and premise lifetime.

The manuscript fingerprint selects the optional development contract. Ordinary
chapter checks must already have established the source and result identities.
"""
import re

from core import fingerprint, load_json, phrases, require, same_keys
from discovery import read_pinned

FIELDS = {"attempt", "gap", "question", "application", "variation", "transfer",
          "lessons", "disclosures", "controls", "introductions"}


def control_record(risk, control):
    """Associate the particular challenge with its control and remaining risk."""
    fields = ("mechanism", "rival", "discriminator", "actors", "status")
    action = ("control", "justification", "cost", "residual")
    return dict(challenge=risk["id"], digest=fingerprint([
        [s.get(k) for k in keys + ("anchors", "sources")]
        for s, keys in [(risk, fields), (control, action)]]))


def _wording(step):
    # Inspect visible guidance as well as the step's title. Exclude references
    # and identifiers, which need not be part of a reader's initial context.
    for key in ("text", "inputs", "obtain", "operation", "warrant", "output",
                "stop", "remedy", "mechanism", "rival", "discriminator", "actors",
                "control", "justification", "cost", "residual", "impact", "reopening",
                "criterion", "boundary", "task", "context", "solution", "fatal"):
        if key in step:
            yield " ".join(step[key].casefold().split())
    for key in ("premises", "rubric"):
        for value in step.get(key, {}).values():
            yield " ".join(value.casefold().split())


def check_order(edges, order, context):
    pos = {k: i for i, k in enumerate(order)}
    for a, b in edges:
        require(a in pos and b in pos and pos[a] < pos[b], "PPL_TEACHING_ORDER",
                f"{context} requires {a} before {b}")


def _specific(text):
    # Reject stand-ins even if the same placeholder occurs in the brief.
    # The test is intentionally conservative. A meaningful comparison
    # between two sentences still needs a reviewer.
    return (phrases(text) and bool(re.search(r"\w", text))
            and not re.fullmatch(r"(?i)\W*(?:(?:please|now)\s+)?(?:try\s+(?:this|it|again)|"
                                 r"think(?:\s+about\s+(?:this|it))?|consider(?:\s+it)?|"
                                 r"tbd|todo|unresolved|placeholder)\W*", text))


def _distinct(texts, target, code):
    tokens = [tuple(re.findall(r"\w+", s.casefold())) for s in texts if _specific(s)]
    require(len(set(tokens)) == len(texts), code,
            "Give different substantive cases and identify the task they leave open", target)


def motivation_version(spec, by, prompt, pair):
    """Pin the independently chosen difficulty to these exact developments."""
    records = {k: [lesson, by[k]["result"], by[k]["text"]] for k, lesson in spec["lessons"].items()
               if lesson["prompt"] == prompt}
    return fingerprint([by[spec["attempt"]]["text"], by[spec["gap"]]["text"],
                        by[spec["question"]]["text"], prompt, by[prompt]["text"],
                        pair["first"], pair["second"], pair["capabilities"], records])


def application_record(step, by, lesson):
    """Retain the status and local evidence for each case use separately."""
    bases = step["premises"]
    scope = step["scope"]
    modes = {n: b.partition(":")[0] for n, b in bases.items()}
    facts = {n: [by[n]["text"], by[n].get("scope"), by[n]["sources"]] for n in bases if n in by}
    digest = fingerprint([step["id"], step["result"], scope, step["status"],
                          step["text"], step["sources"], lesson, bases, facts])
    return dict(result=step["result"], scope=scope, status=step["status"], bases=modes, sha256=digest)


def _audit(spec, by, requirements, proofs, claims):
    difficulties = spec["difficulties"]
    grouped = {}
    for key, use in proofs.items():
        grouped.setdefault(use["prompt"], set()).add(key)
    require(same_keys(difficulties, grouped), "PPL_MOTIVE", "Every development needs a contrast")
    for k, pair in difficulties.items():
        require(same_keys(pair, {"first", "second", "capabilities", "sha256"})
                and same_keys(pair["capabilities"], grouped[k]),
                "PPL_MOTIVE", "Explain the missing capability for each result", by[k])
        _distinct([pair["first"], pair["second"], by[k]["text"],
                   *pair["capabilities"].values()], by[k], "PPL_MOTIVE")
        require(pair["sha256"] == motivation_version(spec, by, k, pair), "PPL_MOTIVE",
                "Reassess the gap, contrasting cases and capability after this change", by[k])
    require({k for k, s in by.items() if s["role"] == "define"} <= spec["introductions"].keys(),
            "PPL_MOTIVE", "State which earlier question requires each definition")
    imports = requirements.get("proof_imports", {})
    for item in imports.values():
        for consumer, use in item["uses"].items():
            require("review" in use, "PPL_PROOF_SCOPE", "Review each mathematical import")
            owner = claims.get(use["warrant"][4:])
            require(owner and "eto:" + owner in by[consumer]["sources"]
                    and (consumer not in proofs or proofs[consumer]["claim"] == "eto:" + owner),
                    "PPL_PROOF_SCOPE", "Select a warrant owned by the consuming claim", by[consumer])
    local = {v["result"]: spec["lessons"][k] for k, v in proofs.items()}
    expected = {}
    for k, s in by.items():
        if s["role"] != "apply":
            continue
        result = s["result"]
        require(result in local or result in imports, "PPL_PROOF_USE",
                "Require a local or imported proof", s)
        expected[k] = application_record(s, by, local.get(result, imports.get(result)))
    require(spec["applications"] == expected, "PPL_APPLICATION_REVIEW",
            "Check the application, scope and standing of every premise")


def unit(spec, chapter, *, strict=False):
    fields = FIELDS | {"difficulties", "applications"} if strict else FIELDS
    require(same_keys(spec, fields), "PPL_DEVELOPMENT", "Check development fields")
    by = chapter["by"]
    graph = chapter["graph"]
    docs, claims, _ = chapter["index"]
    prefix = chapter["requirements"]["before_theory"]
    mandatory = set(by) - graph.optional
    edges = set()

    def event(key, *roles):
        require(isinstance(key, str) and key in mandatory and by[key]["role"] in roles,
                "PPL_DEVELOPMENT", f"Missing compulsory {roles} event at {key}")
        return by[key]

    def prompt(key):
        step = event(key, "recall")
        require(_specific(step["text"]) and any(
            ref.startswith("brief:") and docs.get(ref) == step["text"] for ref in step["sources"]),
            "PPL_MOTIVE", "Bind a substantive prompt to its exact source", step)
        return step

    first = graph.steps[0]["id"]
    attempt, gap, question, application, change, transfer = (
        spec[k] for k in ("attempt", "gap", "question", "application", "variation", "transfer"))
    prompts = [prompt(attempt), prompt(gap)]
    opening = [event(first, "problem"), *prompts, event(question, "question")]
    require(all(s["unit"] in prefix for s in opening)
            and len({s["text"] for s in opening}) == 4, "PPL_MOTIVE",
            "Give the problem, distinct attempt, gap and question in the introduction")
    if strict:
        _distinct([s["text"] for s in opening], opening[0], "PPL_MOTIVE")
    event(application, "apply")
    event(change, "apply", "derive", "demonstrate", "revise")
    event(transfer, "transfer")
    require(by[application]["text"] != by[change]["text"], "PPL_VARIATION",
            "The changed case repeats the original answer")
    edges.update([(first, attempt), (attempt, gap), (gap, question),
                  (question, application), (application, change), (change, transfer)])
    for key, step in by.items():
        if step["role"] in {"define", "state", "prove", "apply"}:
            edges.add((question, key))
            edges.add((key, transfer))
    states = {s["result"]: k for k, s in by.items() if s["role"] == "state"}
    proved = {k for k, s in by.items() if s["role"] == "prove"}
    lessons = spec["lessons"]
    require(proved and same_keys(lessons, proved), "PPL_MOTIVE",
            "Every local proof needs one teaching purpose")
    uses = {}
    for proof, use in lessons.items():
        require(same_keys(use, {"prompt", "claim", "kind"}) and
                use["kind"] in ("warrant", "support", "boundary", "background"),
                "PPL_MOTIVE", f"Classify the use of {proof}")
        k = use["prompt"]
        step = prompt(k)
        target = use["claim"]
        source = event(proof, "prove")
        state = states[source["result"]]
        require(phrases(target) and target.startswith("eto:") and target in source["sources"]
                and claims.get(target[4:]) == target[4:] and target in step["sources"],
                "PPL_MOTIVE", f"Link {proof} and its motivation to the same claim")
        reasons = [r for r in source["sources"] if r.startswith("ejl:") and target[4:] in docs[r]]
        require(reasons, "PPL_MOTIVE", f"Link the justification of {target} to {proof}")
        edges.update([(question, k), (k, state), (state, proof), (proof, transfer)])
        uses[proof] = dict(use, result=source["result"], statement=state, reasons=reasons)
    introductions = spec["introductions"]
    require(isinstance(introductions, dict), "PPL_MOTIVE", "Check introduction anchors")
    for key, motive in introductions.items():
        event(key, "define", "background", "assume")
        source = event(motive, "question", "recall")
        if source["role"] == "recall":
            prompt(motive)
        edges.add((motive, key))
        if strict:
            edges.add((gap, motive))
    if strict:
        _distinct([by[application]["text"], by[change]["text"]], by[change], "PPL_VARIATION")
        _audit(spec, by, chapter["requirements"], uses, claims)
    checks = spec["disclosures"]
    require(isinstance(checks, list) and len(checks) <= len(by), "PPL_DISCLOSURE",
            "Supply a bounded list of investigations")
    budget = 131072
    for row in checks:
        require(same_keys(row, {"trial", "finding", "hint", "revision", "conceal"})
                and isinstance(row["conceal"], list) and 0 < len(row["conceal"]) <= 32
                and all(phrases(p) for p in row["conceal"]), "PPL_DISCLOSURE", "Check the trial")
        trial, finding, hint, revision = (row[k] for k in ("trial", "finding", "hint", "revision"))
        prompt(trial)
        event(finding, "derive", "demonstrate")
        event(hint, "define", "background", "evidence")
        revised = event(revision, "revise")
        require({hint, finding} <= set(revised["needs"]), "PPL_DISCLOSURE",
                "The revision must use the investigation and the proposed mechanism")
        edges.update([(trial, finding), (finding, hint), (hint, revision)])
        tokens = [" ".join(t.casefold().split()) for t in row["conceal"]]
        budget -= len(tokens) * len(by)
        require(budget >= 0, "PPL_BUDGET", "Too many disclosure comparisons")
        for key, s in by.items():
            words = list(_wording(s))
            if strict and key in spec["difficulties"]:
                pair = spec["difficulties"][key]
                words.extend(" ".join(pair[a].casefold().split()) for a in ("first", "second"))
            if key != hint and any(t in v for v in words for t in tokens):
                edges.add((hint, key))
    controls = {k: control_record(by[s["challenge"]], s) for k, s in by.items()
                if s["role"] == "mitigate"}
    require(spec["controls"] == controls, "PPL_CONTROL_SCOPE",
            "Review the link between the challenge, control, cost and residual")
    check_order(edges, by, "Authored route")
    # Every endpoint is compulsory. Check shortcuts here as well as in the
    # independent all-path analysis, including shortcuts that skip both ends.
    pos = {k: i for i, k in enumerate(by)}
    points = {pos[k] for pair in edges for k in pair}
    for a, b in graph.shortcuts:
        require(not any(pos[a] < i < pos[b] for i in points), "PPL_TEACHING_ORDER",
                f"Shortcut from {a} to {b} bypasses the investigation")
    return edges, dict(links=uses, precedence=sorted(edges), controls=len(controls),
                       attempt=attempt, gap=gap, question=question, application=application,
                       variation=change, transfer=transfer,
                       disclosures=len(checks), adequacy="requires review")


def bind(root, contract, chapters):
    data = load_json(read_pinned(root, contract["development"]).decode("utf-8"))
    require(same_keys(data, {"format", "chapters"})
            and data["format"] in ("PPL-development/1", "PPL-development/2")
            and same_keys(data["chapters"], chapters), "PPL_DEVELOPMENT",
            "Bind every chapter to its teaching obligations")
    report, links = {}, []
    for name, chapter in chapters.items():
        strict = data["format"] == "PPL-development/2"
        edges, report[name] = unit(data["chapters"][name], chapter, strict=strict)
        if strict:
            report[name].update(difficulties=data["chapters"][name]["difficulties"],
                                applications=data["chapters"][name]["applications"],
                                introductions=data["chapters"][name]["introductions"])
        chapter["teaching_order"] = edges
        chapter["teaching_return"] = data["chapters"][name]["application"]
        links.extend((name + "." + a, name + "." + b) for a, b in sorted(edges))
    return report, links
