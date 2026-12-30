"""Compose checked chapter graphs. Keep declared knowledge separate from instruction."""
from collections import defaultdict
from graphlib import CycleError, TopologicalSorter

from core import Graph, Problem, identifiers, phrases, require, same_keys, semantics
import proof_links
import routes
import sources


def dependencies(book, contract, chapters):
    """Resolve every import before scheduling. A qualified binding cannot be waived."""
    graph = TopologicalSorter()
    links, entry = {}, defaultdict(list)
    require(list(chapters) == book["chapters"], "PPL_ORDER", "Chapter sequence differs from declarations")
    for name, chapter in chapters.items():
        graph.add(name)
        bindings = contract["chapters"][name]["imports"]
        require(same_keys(bindings, chapter["graph"].imports), "PPL_IMPORT",
                f"Bind every import of {name} exactly once")
        for key, target in bindings.items():
            address = f"{name}.{key}"
            require(phrases(target), "PPL_IMPORT", f"Missing supplier for {address}")
            provider, dot, step = target.partition(".")
            if not dot:
                require(target in contract["skills"], "PPL_IMPORT", f"Unknown skill {target} for {address}")
                entry[target].append(address)
                continue
            require(provider in chapters, "PPL_IMPORT", f"Unknown supplier {target} for {address}")
            owner = chapters[provider]
            event = owner["by"].get(step)
            require(event and step in owner["active"] and step not in owner["graph"].optional,
                    "PPL_IMPORT", f"Absent, optional or expired supplier {target}")
            require(event["role"] in {"define", "background", "prove"} and event.get("scope", "general") == "general",
                    "PPL_EXPORT", f"{target} cannot supply general entry knowledge")
            for use in chapter["graph"].steps:
                if key in use.get("components", []):
                    require(event["role"] == "define", "PPL_COMPONENT", f"{address} needs a definition", use)
            links[address] = target
            graph.add(name, provider)
    require(links == book["supplies"], "PPL_SUPPLY", "Supply declarations disagree with chapter bindings")
    try:
        tuple(graph.static_order())
    except CycleError as exc:
        raise Problem("PPL_CYCLE", "Circular chapter imports: " + " -> ".join(exc.args[1])) from exc
    order = {k: i for i, k in enumerate(book["chapters"])}
    for use, target in links.items():
        require(order[target.split(".")[0]] < order[use.split(".")[0]], "PPL_ORDER",
                f"{target} must be taught before {use}")
    proof_links.bind(chapters, links)
    return dict(entry), links


def knowledge(contract, book):
    skills, lessons = contract["skills"], contract["lessons"]
    require(isinstance(skills, dict) and identifiers(list(skills)) and all(map(phrases, skills.values()))
            and isinstance(lessons, dict) and identifiers(list(lessons)), "PPL_SKILL",
            "Name the entry skills and the available prerequisite lessons")
    require(len(skills) <= 1024 and len(lessons) <= 256, "PPL_BUDGET", "Knowledge inventory too large")
    require(book["profiles"] == contract["profiles"] and book["routes"] == contract["routes"],
            "PPL_PROFILE", "Reader profiles or required routes differ from the approved inventory")
    require(0 < len(book["routes"]) <= 64 and 0 < len(book["profiles"]) <= 64, "PPL_BUDGET",
            "Supply one to 64 routes and profiles")
    for name, known in book["profiles"].items():
        require(identifiers(known) and set(known) <= skills.keys(), "PPL_SKILL",
                f"Unknown or repeated entry skill in {name}")
    require({x["profile"] for x in book["routes"].values()} == book["profiles"].keys(),
            "PPL_PROFILE", "Every reader profile must have a route and every route a profile")
    for key, item in lessons.items():
        require(same_keys(item, {"teaches", "requires", "instruction", "minutes"})
                and identifiers(item["teaches"]) and item["teaches"] and identifiers(item["requires"])
                and set(item["requires"]).isdisjoint(item["teaches"])
                and set(item["requires"] + item["teaches"]) <= skills.keys()
                and phrases(item["instruction"]) and type(item["minutes"]) is int
                and 0 < item["minutes"] <= 1440, "PPL_LESSON", f"Invalid prerequisite lesson {key}")


def shortest(graph):
    """Shortest permitted path in the chapter DAG. Each compulsory step is guaranteed."""
    ids = [step["id"] for step in graph.steps]
    positions = {k: i for i, k in enumerate(ids)}
    jumps = defaultdict(list)
    for start, stop in graph.shortcuts:
        jumps[positions[start]].append(positions[stop])
    cost = [1] * len(ids)
    successor = {}
    for i in range(len(ids) - 2, -1, -1):
        nxt = min([i + 1] + jumps[i], key=lambda j: cost[j])
        successor[i] = nxt
        cost[i] += cost[nxt]
    selected, i = [], 0
    while True:
        selected.append(ids[i])
        if i not in successor:
            return selected
        i = successor[i]


def curriculum(chapters, style):
    """Precedence graph of selected chapter events. Preserve changes of scope."""
    nodes, edges, omitted, pivots = [], set(), [], 0
    for name, chapter in chapters.items():
        graph, spec = chapter["graph"], chapter["requirements"]
        ids = shortest(graph)
        keep = set(ids)
        prefix = name + "."
        omitted.extend(prefix + key for key in sorted(graph.optional - keep))
        if nodes:
            edges.add((nodes[-1], prefix + ids[0]))
        nodes.extend(prefix + key for key in ids)
        before, revision, segment = [], None, []
        # General theory consists of the results and what they depend on.
        # An unrelated definition introduced during a later case belongs there.
        theory = set()
        for key in reversed(ids):
            event = chapter["by"][key]
            if event["role"] in {"state", "prove"} or key in theory:
                theory.add(key)
                theory.update(set(event["needs"]) - graph.imports)
        for key in ids:
            step = chapter["by"][key]
            if key != ids[0]:
                edges.add((prefix + ids[0], prefix + key))
            if key != ids[-1]:
                edges.add((prefix + key, prefix + ids[-1]))
            for source in step["needs"] + step.get("history", []):
                if source not in graph.imports:
                    require(source in keep, "PPL_ROUTE", f"Missing {source} for {key}", step)
                    edges.add((prefix + source, prefix + key))
            if step["unit"] in spec["before_theory"]:
                if before:
                    edges.add((before[-1], prefix + key))
                before.append(prefix + key)
                theory.discard(key)
            # A revision is a boundary for the entire case. No alternative
            # sequence can move the old argument past a withdrawal or vice versa.
            if revision:
                edges.add((revision, prefix + key))
            if step["role"] == "revise":
                edges.update((prefix + prev, prefix + key) for prev in segment)
                revision, segment = prefix + key, []
            else:
                segment.append(key)
        if before:
            edges.update((before[-1], prefix + x) for x in ids if prefix + x not in before)
        # Motivation constrains presentation without becoming a logical premise.
        edges.update((prefix + a, prefix + b) for a, b in chapter.get("teaching_order", ()))
        # A subsequent investigation may depend on the answer to the
        # opening problem. Only pivot the first development around the trial.
        if "teaching_return" in chapter:
            theory.intersection_update(ids[:ids.index(chapter["teaching_return"])])
        trial = chapter["preview"]
        if trial:
            require(theory and set(trial) <= keep and all(
                chapter["by"][x]["role"] in {"evidence", "assume", "demonstrate", "derive", "procedure"}
                and chapter["by"][x].get("scope") != "general" for x in trial),
                "PPL_PREVIEW", f"Name a concrete trial and general results in {name}")
            pivots += 1
            if style in {"example-first", "theory-first"}:
                require(len(trial) * len(theory) <= 131072, "PPL_BUDGET", "Too many ordering constraints")
                for event in trial:
                    for result in theory:
                        pair = (prefix + event, prefix + result)
                        edges.add(pair if style == "example-first" else pair[::-1])
        if style == "remediation":
            edges.update((prefix + left, prefix + right) for left, right in zip(ids, ids[1:]))
        require(len(edges) <= 131072, "PPL_BUDGET", "Too many precedence constraints")
    require(style == "remediation" or pivots, "PPL_PREVIEW", "No example and theory pair to reorder")
    return nodes, edges, omitted


def schedule(chapters, contract, entry, known, style, optimise):
    """Optimise repetition among the declared prerequisite lessons, then teaching time."""
    nodes, edges, omitted = curriculum(chapters, style)
    missing = entry.keys() - set(known)
    if missing and style != "remediation":
        raise Problem("PPL_KNOWLEDGE", f"Missing entry skills {sorted(missing)}")
    # Remedial lessons are independent. They may rely on the profile's entry
    # knowledge only. Every selected lesson precedes the first chapter.
    available = {"@" + k: lesson for k, lesson in contract["lessons"].items()
                 if missing.intersection(lesson["teaches"]) and set(lesson["requires"]) <= set(known)}
    groups = [{k for k, item in available.items() if skill in item["teaches"]} for skill in sorted(missing)]
    gaps = [k for k, g in zip(sorted(missing), groups) if not g]
    require(not gaps, "PPL_KNOWLEDGE", f"No accessible lesson for {gaps}")
    # Every feasible cover teaches each missing skill at least once.
    # Subtracting that fixed count leaves redundant or out-of-scope exposures.
    scale = 1 + sum(item["minutes"] for item in available.values())
    costs = {k: scale * len(v["teaches"]) + v["minutes"] for k, v in available.items()}
    edges.update((k, nodes[0]) for k in available)
    model = optimise(list(available) + nodes, edges, costs, groups)
    if model["status"] == "infeasible":
        raise Problem("PPL_SEQUENCE", f"Required dependencies preclude {style}")
    require(model["status"] == "optimal", "PPL_SOLVER", f"Order synthesis {model['status']}")
    selected = model["included"]
    position = {key: i for i, key in enumerate(model["order"])}
    require(len(position) == len(model["order"]) and len(selected) == len(set(selected))
            and set(selected) <= available.keys() and position.keys() == set(nodes) | set(selected)
            and all(position[a] < position[b] for a, b in edges if a in position and b in position),
            "PPL_DISAGREEMENT", "Synthesised order violates precedence or coverage")
    gained = {s for k in selected for s in available[k]["teaches"]}
    require(missing <= gained, "PPL_KNOWLEDGE", "Synthesised preparation misses an import")
    replay(chapters, model["order"])
    return dict(model, omitted=omitted, missing=sorted(missing), minutes=sum(available[k]["minutes"] for k in selected),
                repetition=sum(len(available[k]["teaches"]) for k in selected) - len(missing),
                instruction={k: available[k]["instruction"] for k in selected})


def replay(chapters, order):
    """Check active dependencies and role rules again in the proposed linear order."""
    grouped = defaultdict(list)
    for event in order:
        if event.startswith("@"):
            require(not grouped, "PPL_REPLAY", "Remediation occurs after chapter entry")
        else:
            name, key = event.split(".")
            require(name not in grouped or name == next(reversed(grouped)), "PPL_REPLAY",
                    f"Interleaved chapter {name}")
            grouped[name].append(key)
    require(list(grouped) == list(chapters), "PPL_REPLAY", "Invalid chapter order")
    for name, chapter in chapters.items():
        ids = grouped[name]
        graph = chapter["graph"]
        require(len(ids) == len(set(ids)) and chapter["by"].keys() - set(ids) <= graph.optional,
                "PPL_REPLAY", f"Missing or repeated mandatory event in {name}")
        steps = [chapter["by"][k] for k in ids]
        candidate = Graph(steps, graph.imports, set(), [])
        result = routes.analyse(*candidate.args())
        require(not result["issues"], "PPL_REPLAY", f"Invalid order in {name}: {result['issues'][:1]}")
        symbols = semantics(chapter["requirements"], candidate)
        # The full source index includes optional content. Preserve coverage
        # on the authored plan and recheck the references used in this path.
        sources.resolve(candidate, symbols, chapter["index"], complete=False)
