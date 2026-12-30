"""Inspect cross-outline definition uses without assuming a chapter sequence."""
from collections import defaultdict
from graphlib import CycleError, TopologicalSorter
from hashlib import sha256
import os
from pathlib import Path
import re

from core import Problem, require
import sources


def _files(root):
    require(root.is_dir() and not root.is_symlink(), "PPL_OUTLINE_ROOT", "Use a real outline directory")
    folders, files, count = [root], [], 0
    while folders:
        with os.scandir(folders.pop()) as entries:
            for entry in entries:
                count += 1
                require(count <= 50000, "PPL_BUDGET", "More than 50,000 directory entries")
                if entry.is_symlink():
                    continue
                if entry.is_dir(follow_symlinks=False):
                    folders.append(Path(entry.path))
                elif entry.name.endswith(".eto") and entry.is_file(follow_symlinks=False):
                    files.append(Path(entry.path))
                    require(len(files) <= 256, "PPL_BUDGET", "More than 256 outlines")
    require(files, "PPL_OUTLINE_ROOT", "No regular .eto files under this root")
    return sorted(files)


def scan(root, frontend):
    """Return explicit provider→consumer edges and an example cycle, if one exists."""
    root = Path(root)
    files = _files(root)
    root = root.resolve(strict=True)
    owners, uses, digests, issues = defaultdict(list), defaultdict(list), {}, []
    total = sites = 0
    for path in files:
        actual = path.resolve(strict=True)
        require(actual.is_relative_to(root) and not path.is_symlink(), "PPL_PATH", "Unsafe outline path")
        file = actual.relative_to(root).as_posix()
        raw = sources.read(actual)
        total += len(raw)
        require(total <= 16 * 1024**2, "PPL_BUDGET", "Outlines exceed 16 MiB")
        digests[file] = sha256(raw).hexdigest()
        try:
            records = frontend("eto", raw)
        except Problem as exc:
            raise Problem(exc.issue["code"], f"{file}: {exc}") from exc
        sites += len(records)
        for label, references in records.items():
            declared = [r[4:] for r in references if r.startswith("def:")]
            if declared and (not re.fullmatch(r"D[0-9]+", label) or len(declared) != 1):
                issues.append({"code": "PPL_OUTLINE_OWNER", "file": file, "site": label,
                               "message": "One D site must own one definition name"})
            for term in declared:
                owners[term].append((file, label))
            for ref in references:
                if ref.startswith("uses:"):
                    uses[ref[5:]].append((file, label))

    edges = defaultdict(dict)
    cross = 0
    for term in sorted(owners.keys() | uses.keys()):
        providers = owners.get(term, [])
        if len(providers) != 1:
            issues.append({"code": "PPL_OUTLINE_AMBIGUOUS" if providers else "PPL_OUTLINE_MISSING",
                           "message": f"{term} needs one provider", "providers": providers,
                           "consumers": uses.get(term, [])})
            continue
        source, site = providers[0]
        for target, label in uses.get(term, []):
            if source != target:
                cross += 1
                links = edges[source, target]
                links.setdefault(term, {"definition": site, "uses": []})["uses"].append(label)

    # The sort only checks whether whole chapters could respect all edges.
    # A tie resolved by file name would carry no instructional significance.
    graph = TopologicalSorter()
    for source, target in sorted(edges):
        graph.add(target, source)
    try:
        graph.prepare()
    except CycleError as exc:
        issues.append({"code": "PPL_OUTLINE_CYCLE", "cycle": exc.args[1],
                       "message": "No whole-chapter order meets these definition dependencies"})
    return {"structure": "fail" if issues else "pass", "issues": issues,
            "files": len(files), "sha256": digests, "sites": sites, "definitions": len(owners),
            "uses": sum(map(len, uses.values())), "cross_chapter_uses": cross,
            "cross_chapter_edges": len(edges),
            "edges": [{"provider": a, "consumer": b, "terms": edges[a, b]} for a, b in sorted(edges)],
            "semantic_adequacy": "unassessed", "reader_learning": "unmeasured"}
