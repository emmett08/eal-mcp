"""Build the independently supplied source index. No paths come from PPL text."""
from collections import defaultdict
from hashlib import sha256
from pathlib import Path
import re

import reviews
import risk_links
from core import SHA, load_json, phrases, require, same_keys

# Existing PPL/1 consumers use KINDS as their required chapter inventory.
# New links are optional. When present, every occurrence must be mapped.
KINDS = {"problem", "question", "stage", "answers", "builds", "raises",
         "bias", "failure", "interaction", "mitigation", "residual"}
ANCHOR_KINDS = KINDS | risk_links.OWNERS.keys()
OWNERS = {"question": {"question"}, "problem": {"problem"}, "answers": {"answer"},
          **risk_links.OWNERS}


def read(path):
    with path.open("rb") as stream:
        data = stream.read(2**21 + 1)
    require(len(data) <= 2**21, "PPL_BUDGET", "Input larger than 2 MiB")
    return data


def documents(root, declarations, frontend):
    """Index every ETO site, EJL proposition, mathematical result and teaching brief."""
    root = root.resolve(strict=True)
    require(isinstance(declarations, dict) and 0 < len(declarations) <= 64,
            "PPL_DOCUMENT", "Supply between one and 64 documents")
    index, claims, results = {}, {}, {}
    cache, review_files = {}, {}
    total = 0

    def checked(spec, name):
        nonlocal total
        require(same_keys(spec, {"path", "sha256"}) and phrases(spec["path"])
                and isinstance(spec["sha256"], str) and SHA.fullmatch(spec["sha256"]),
                "PPL_DOCUMENT", f"Invalid source declaration {name}")
        path = Path(spec["path"])
        actual = (root / path).resolve(strict=True)
        require(not path.is_absolute() and actual.is_relative_to(root) and actual.is_file(),
                "PPL_PATH", f"{name} is outside the source root or is not a file")
        if actual not in cache:
            raw = read(actual)
            total += len(raw)
            require(total <= 16*1024**2, "PPL_BUDGET", "Sources exceed 16 MiB")
            cache[actual] = (raw, sha256(raw).hexdigest())
        raw, digest = cache[actual]
        require(digest == spec["sha256"], "PPL_STALE", f"Source changed for {name}")
        return raw

    for name, spec in declarations.items():
        require(re.fullmatch(r"(eto|ejl|math|brief|review):[a-z][a-z0-9-]*", name),
                "PPL_DOCUMENT", f"Invalid document identifier {name}")
        raw = checked(spec, name)
        kind, topic = name.split(":")
        if kind == "review":
            review_files[topic] = load_json(raw.decode("utf-8"))
            continue
        if kind in {"eto", "ejl"}:
            records = frontend(kind, raw)
            if kind == "eto":
                owners = frontend("owners", raw)
                claims.update({topic+"."+key: topic+"."+v[0] for key, v in owners.items()})
        else:
            records = load_json(raw.decode("utf-8"))
        require(isinstance(records, dict) and records, "PPL_DOCUMENT", f"Empty source {name}")
        for key, item in records.items():
            require(phrases(key) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._:-]*", key),
                    "PPL_DOCUMENT", f"Invalid source key {key}")
            ref = name+"."+key
            if kind == "math":
                if isinstance(item, dict) and "companion" in item:
                    location = item["companion"]
                    require(same_keys(location, {"file", "marker"}) and phrases(location["marker"]),
                            "PPL_MATH", f"Missing companion locator for {key}")
                    text = checked(location["file"], key).decode("utf-8")
                    require(text.count(location["marker"]) == 1, "PPL_MATH",
                            f"Companion marker for {key} must occur exactly once")
                    item = {k: v for k, v in item.items() if k != "companion"}
                require(key not in results and same_keys(item, {"statement", "proof", "requires"})
                        and phrases(item["statement"]) and phrases(item["proof"])
                        and isinstance(item["requires"], list) and all(map(phrases, item["requires"]))
                        and len(set(item["requires"])) == len(item["requires"]),
                        "PPL_MATH", f"Invalid or ambiguous mathematical result {key}")
                results[key] = (ref, item["requires"])
            elif kind == "brief":
                require(phrases(item), "PPL_DOCUMENT", f"Empty teaching brief {ref}")
            index[ref] = item
    reviews.check(index, review_files, checked)
    return index, claims, results


def math_sites(index, steps):
    """Use first document citation in the plan, then line order within each outline."""
    documents = {}
    for step in steps:
        for ref in step["sources"]:
            if ref.startswith("eto:"):
                documents.setdefault(ref.partition(".")[0], {})
    for site, refs in index.items():
        if site.startswith("eto:"):
            document = site.partition(".")[0]
            require(document in documents, "PPL_COVERAGE", f"Unmapped ETO document {document}")
            documents[document][site] = refs
    return {site: refs for doc in documents.values() for site, refs in doc.items()}


def math_references(indices, *, chapter_only=False):
    """Resolve typed ETO imports in reading order, independently of teaching anchors.

    The frontend checks declaration roles and syntax. Only the manuscript can
    close references whose providers lie outside the current chapter.
    """
    owners, external, unpinned_uses = {}, {}, {}
    targets = {"applies": "math", "requires": "assumption"}
    for index in indices:
        for site, refs in index.items():
            if not site.startswith("eto:"):
                continue
            declaration = None
            group = set(refs)
            required = {a for a in group if a.startswith("requires:")}
            inherited = []
            for anchor in refs:
                kind, _, target = anchor.partition(":")
                key = target.partition("@")[0]
                if kind in {"math", "assumption"}:
                    require(key not in owners, "PPL_MATH_OWNER", f"{site} repeats owner of {key}")
                    declaration = key, kind, target
                if kind == "uses":
                    if key not in owners:
                        unpinned_uses.setdefault(key, site)
                    elif owners[key][2].partition(".")[2].startswith("D"):
                        pin = "applies:" + owners[key][1]
                        require(pin in group, "PPL_MATH_REFERENCE", f"{site} must also cite {pin}")
                if kind not in targets:
                    continue
                expected = targets[kind]
                if key not in owners:
                    require(chapter_only, "PPL_MATH_REFERENCE", f"{site} needs an earlier {expected}:{target}")
                    require(external.setdefault(key, (expected, target)) == (expected, target),
                            "PPL_MATH_REFERENCE", f"{site} conflicts with another import of {key}")
                    continue
                role, versioned, owner, premises = owners[key]
                require(role == expected, "PPL_MATH_REFERENCE",
                        f"{site} needs {expected}:{target}, found {role} at {owner}")
                require(target == versioned, "PPL_MATH_VERSION",
                        f"{site} uses {target}, but {owner} declares {versioned}")
                if owner.partition(".")[2].startswith("D"):
                    require("uses:" + key in group, "PPL_MATH_REFERENCE",
                            f"{site} must also cite uses:{key} for {owner}")
                inherited.append((owner, premises))
            # Check stale versions before diagnosing an omitted prerequisite.
            # Every earlier declaration already includes its inherited premises.
            for owner, premises in inherited:
                missing = premises - required
                require(not missing, "PPL_MATH_DEPENDENCY", f"{site} needs {sorted(missing)} from {owner}")
            if declaration:
                key, kind, target = declaration
                if site.partition(".")[2].startswith("D"):
                    require(key not in unpinned_uses, "PPL_MATH_REFERENCE",
                            f"Premature use of {key} at {unpinned_uses.get(key)}")
                require(key not in external, "PPL_MATH_REFERENCE", f"Use of {key} before declaration at {site}")
                owners[key] = kind, target, site, required
    return sorted(external)


def resolve(graph, symbols, indexed, *, complete=True):
    index, claims, results = indexed
    back = defaultdict(list)
    by = {s["id"]: s for s in graph.steps}
    sites = {ref: value for ref, value in index.items() if ref.startswith("eto:")}
    declarations, anchor_uses = {}, defaultdict(list)
    links = set()
    order = {ref: i for i, ref in enumerate(sites)}
    for ref, refs in sites.items():
        for a in refs:
            if a.startswith("question:"):
                require(a not in declarations, "PPL_ANCHOR", f"Duplicate ETO {a}")
                declarations[a] = ref
            if a.startswith("ejl:"):
                links.add((a, claims[ref[4:]]))
    applications = {(ref, claim) for ref in index if ref.startswith("ejl:") for claim in index[ref]
                    if not claim.startswith("eal:")}
    require(links == applications, "PPL_EJL", f"ETO/EJL use mismatch {sorted(links ^ applications)[:4]}")
    proofs, statements = symbols["proofs"], symbols["statements"]
    require(results.keys() == proofs.keys(), "PPL_MATH",
            f"Unmatched mathematical inventory {sorted(results.keys() ^ proofs.keys())}")
    for key, (source, prior) in results.items():
        proof = by[proofs[key]]
        statement = by[statements[key]]
        require(source in proof["sources"] and source in statement["sources"],
                "PPL_MATH", f"Bind both statement and proof to {source}", proof)
        for dep in prior:
            expected = proofs.get(dep, dep if dep in graph.imports else None)
            require(expected and expected in proof["needs"] + statement["needs"],
                    "PPL_MATH", f"{key} requires the proof or explicit import of {dep}", proof)
    covered = set()
    questions, raised = {}, set()
    for s in graph.steps:
        assigned = set(s["sources"])
        require(assigned <= index.keys(), "PPL_SOURCE", f"Unknown source {sorted(assigned-index.keys())}", s)
        expected = {a for ref in assigned & sites.keys() for a in sites[ref] if a.startswith("ejl:")}
        require(expected == {ref for ref in assigned if ref.startswith("ejl:")},
                "PPL_EJL", "Attach exactly the EJL references of the selected ETO sites", s)
        if s["role"] == "apply" and s["result"] not in symbols.get("proof_imports", ()):
            require(results[s["result"]][0] in assigned, "PPL_MATH",
                    "Attach the mathematical source for this application", s)
        for a in s.get("anchors", []):
            kind, target = a.split(":")
            origins = sorted(ref for ref in assigned & sites.keys() if a in sites[ref])
            require(kind in ANCHOR_KINDS and origins, "PPL_ANCHOR", f"No matching ETO occurrence for {a}", s)
            require(kind not in OWNERS or s["role"] in OWNERS[kind],
                    "PPL_ANCHOR", f"{a} cannot bind to {s['role']}", s)
            if kind in {"answers", "builds"}:
                dest = declarations.get("question:"+target) if kind == "answers" else "eto:"+target
                for origin in origins:
                    require(dest in sites and (origin.partition(".")[0] != dest.partition(".")[0]
                            or order[dest] < order[origin]), "PPL_ANCHOR",
                            f"{a} must refer to a prior site in its outline", s)
            anchor_uses[a].append(s["id"])
            if kind == "question":
                require(target not in questions, "PPL_ANCHOR", f"Duplicate teaching owner for {a}", s)
                questions[target] = s["id"]
            if kind == "answers":
                require(questions.get(target) == s["question"], "PPL_ANCHOR",
                        f"Answer does not return to {target}", s)
            if kind == "raises":
                raised.add(target)
                require("question:"+target in declarations, "PPL_ANCHOR", f"Missing question {target}", s)
            if kind == "builds":
                require(any(prev in s["needs"] for prev in back["eto:"+target]),
                        "PPL_ANCHOR", f"Require an earlier event teaching {target}", s)
            covered.update((ref, a) for ref in origins)
        for ref in s["sources"]:
            back[ref].append(s["id"])
    risk_links.check(graph.steps, sites)
    require(not complete or set(index) == set(back), "PPL_COVERAGE", f"Unmapped sources {sorted(set(index)-set(back))[:6]}")
    missing = {(ref, a) for ref, refs in sites.items() for a in refs if a.partition(":")[0] in ANCHOR_KINDS} - covered
    require(not complete or not missing, "PPL_ANCHOR", f"Unmapped ETO occurrences {sorted(missing)[:4]}")
    require(raised <= questions.keys(), "PPL_ANCHOR", "Missing teaching destination for a raised question")
    return {"sources": dict(back), "anchors": sorted(covered), "anchor_uses": dict(anchor_uses),
            "uses": {k: s["sources"] for k, s in by.items()}}
