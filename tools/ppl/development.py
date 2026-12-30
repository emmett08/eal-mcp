"""Teaching precedence is independent of entailment and premise lifetime.

The manuscript fingerprint selects the optional development contract. Ordinary
chapter checks must already have established the source and result identities.
"""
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


def unit(spec, chapter):
    require(same_keys(spec, FIELDS), "PPL_DEVELOPMENT", "Check development fields")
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
        require(any(ref.startswith("brief:") and docs.get(ref) == step["text"]
                    for ref in step["sources"]), "PPL_MOTIVE", "Bind the exact teaching prompt", step)
        return step

    first = graph.steps[0]["id"]
    attempt, gap, question, application, change, transfer = (
        spec[k] for k in ("attempt", "gap", "question", "application", "variation", "transfer"))
    prompts = [prompt(attempt), prompt(gap)]
    opening = [event(first, "problem"), *prompts, event(question, "question")]
    require(all(s["unit"] in prefix for s in opening)
            and len({s["text"] for s in opening}) == 4, "PPL_MOTIVE",
            "Give the problem, distinct attempt, gap and question in the introduction")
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
        prompt(motive)
        edges.add((motive, key))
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
            if key != hint and any(t in v for v in _wording(s) for t in tokens):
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
    require(same_keys(data, {"format", "chapters"}) and data["format"] == "PPL-development/1"
            and same_keys(data["chapters"], chapters), "PPL_DEVELOPMENT",
            "Bind every chapter to its teaching obligations")
    report, links = {}, []
    for name, chapter in chapters.items():
        edges, report[name] = unit(data["chapters"][name], chapter)
        chapter["teaching_order"] = edges
        chapter["teaching_return"] = data["chapters"][name]["application"]
        links.extend((name + "." + a, name + "." + b) for a, b in sorted(edges))
    return report, links
