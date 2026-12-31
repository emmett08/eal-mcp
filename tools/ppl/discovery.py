"""Find obligations in pinned teaching sources before consulting a candidate plan."""
from collections import Counter, defaultdict
from hashlib import sha256
from pathlib import Path
import re

from core import FIELDS, SHA, identifiers, load_json, phrases, require, same_keys
import sources


KINDS = {"theorem", "lemma", "corollary", "proposition"}
ROLES = {**dict.fromkeys(KINDS, "state"), "definition": "define", "assumption": "assume",
         "proof": "prove"}
LITERAL = {"verbatim", "Verbatim", "comment", "lstlisting", "minted"}
TOKEN = re.compile(
    r"\\(?:(begin|end)\s*\{\s*([a-zA-Z]+)(\*?)\s*\}|label\s*\{([^{}\n]+)\}|"
    r"verb\*?([^a-zA-Z\s])|[^\n])|%[^\n]*")


def _blocks(text, name):
    """Scan explicit TeX environments. Do not expand commands or read includes."""
    counts = Counter()
    current, previous = None, None
    line, offset = 1, 0
    while token := TOKEN.search(text, offset):
        line += text.count("\n", offset, token.start())
        tag, kind, star, label, delim = token.groups()
        end = token.end()
        if delim:
            stop = text.find(delim, end)
            require(stop >= 0 and "\n" not in text[end:stop], "PPL_TEX", f"{name}:{line} unfinished verb")
            end = stop + 1
        elif tag == "begin" and kind in LITERAL:
            close = "\\end{" + kind + star + "}"
            stop = text.find(close, end)
            require(stop >= 0, "PPL_TEX", f"{name}:{line} unfinished {kind}")
            end = stop + len(close)
        elif kind in ROLES:
            if tag == "begin":
                require(current is None, "PPL_TEX", f"{name}:{line} nested mathematical blocks")
                counts[kind] += 1
                current = {"kind": kind, "line": line, "labels": []}
                if kind == "proof" and previous:
                    key, last = previous
                    gap = re.sub(r"%[^\n]*", "", text[last:token.start()])
                    if not gap.strip():
                        current["follows"] = name + "." + key
                opening = kind + star
            else:
                require(current and opening == kind + star, "PPL_TEX", f"{name}:{line} unmatched {kind}")
                key = f"{kind}.{counts[kind]}"
                previous = (key, end) if kind in KINDS else None
                yield key, current
                current = None
        elif current and label:
            current["labels"].append(label)
        line += text.count("\n", token.start(), end)
        offset = end
    require(current is None, "PPL_TEX", f"{name} unfinished mathematical block")


def read_pinned(root, spec):
    require(same_keys(spec, {"path", "sha256"}) and phrases(spec["path"])
            and isinstance(spec["sha256"], str) and SHA.fullmatch(spec["sha256"]),
            "PPL_DISCOVERY", "Expected a file name and SHA-256")
    path = Path(spec["path"])
    actual = (root / path).resolve(strict=True)
    require(not path.is_absolute() and actual.is_relative_to(root) and actual.is_file(),
            "PPL_PATH", "Discovery file outside the source root or unavailable")
    raw = sources.read(actual)
    require(sha256(raw).hexdigest() == spec["sha256"], "PPL_STALE", f"Discovery source changed: {path}")
    return raw


def discover(root, spec, frontend, *, prior_scans=None):
    """Expose candidates even when no teaching step or crosswalk exists yet."""
    fields = {"definitions", "assumptions", "results", "tex", "shared_tex", "expect"}
    require(isinstance(spec, dict) and {"format", "documents"} <= spec.keys()
            and spec.keys() <= fields | {"format", "documents"}
            and spec["format"] == "PPL-discovery/1"
            and all(isinstance(spec.get(k, {}), dict) for k in fields),
            "PPL_DISCOVERY", "Expected an independent PPL-discovery/1 inventory")
    root = root.resolve(strict=True)
    documents = spec["documents"]
    records, _, math = sources.documents(root, documents, frontend)
    found = {k: spec.get(k, {}) for k in ("definitions", "assumptions", "results", "expect")}
    found.update(documents=documents, sites=sorted(records), math={k: v[0] for k, v in math.items()})
    candidates, anchors = {}, {}
    for ref, record in records.items():
        if ref.startswith("eto:"):
            label = ref.partition(".")[2]
            if re.fullmatch(r"D[0-9]+", label):
                candidates[ref] = ["define"]
            elif re.fullmatch(r"A[0-9]+", label):
                candidates[ref] = ["assume", "evidence"]
            refs = [a for a in record if a.partition(":")[0] in sources.ANCHOR_KINDS]
            if refs:
                anchors[ref] = refs
    tex, blocks, bindings = spec.get("tex", {}), {}, {}
    require(len(tex) <= 64 and identifiers(list(tex)), "PPL_TEX", "Invalid TeX discovery file list")
    total, files = 0, set()
    for name, data in tex.items():
        require(same_keys(data, {"file", "bindings"}) and isinstance(data["bindings"], dict),
                "PPL_TEX", f"Expected file and bindings for {name}")
        raw = read_pinned(root, data["file"])
        total += len(raw)
        require(total <= 16 * 1024**2, "PPL_BUDGET", "TeX inventory exceeds 16 MiB")
        file = data["file"]["path"]
        require(file not in files, "PPL_TEX", f"Repeated TeX file {file}")
        files.add(file)
        for key, block in _blocks(raw.decode("utf-8"), name):
            require(len(blocks) < 4096, "PPL_BUDGET", "Too many mathematical blocks")
            blocks[name + "." + key] = dict(block, path=file)
        bindings.update({name + "." + k: v for k, v in data["bindings"].items()})
    # A cited TeX file may contain further results outside the registered marker.
    companions = {}
    for name, data in documents.items():
        if name.startswith("math:"):
            for result in load_json(read_pinned(root, data).decode("utf-8")).values():
                if "companion" in result:
                    path = result["companion"]["file"]["path"]
                    if path.lower().endswith(".tex"):
                        companions[path] = result["companion"]["file"]["sha256"]
    # A later lesson can use a different passage in an already checked
    # companion. Its own mathematical sources still pin the file and marker.
    shared = spec.get("shared_tex", {})
    for path, owner in shared.items():
        require(path in companions and path not in files and phrases(owner)
                and (prior_scans or {}).get(owner, {}).get(path) == companions[path],
                "PPL_TEX", f"{path} needs a full scan of this revision in an earlier chapter")
    return dict(found, blocks=blocks, bindings=bindings, candidates=candidates, anchors=anchors,
                unscanned=sorted(companions.keys() - files - shared.keys()))


def _match(expected, actual, what):
    different = sorted(k for k in expected.keys() | actual.keys()
                       if k not in expected or k not in actual or expected[k] != actual[k])
    require(not different, "PPL_DISCOVERY", f"Unmatched {what}: {different[:8]}")


def check(found, steps, contract):
    """Compare the independent scan with both the reviewed inventory and its plan."""
    _match(found["documents"], contract["documents"], "source files or revisions")
    by = {s["id"]: s for s in steps}
    require(len(by) == len(steps), "PPL_DISCOVERY", "Repeated teaching step")
    linked = defaultdict(list)
    for step in steps:
        for ref in step["sources"]:
            linked[ref].append(step)
    missing = set(found["sites"]) ^ linked.keys()
    require(not missing, "PPL_DISCOVERY", f"Unmatched source sites: {sorted(missing)[:8]}")
    for ref, roles in found["candidates"].items():
        require(any(s["role"] in roles for s in linked[ref]), "PPL_DISCOVERY",
                f"{ref} needs one of {roles}")
    for ref, roles in found["expect"].items():
        require(ref in linked and identifiers(roles) and roles and set(roles) <= FIELDS.keys()
                and set(roles) <= {s["role"] for s in linked[ref]},
                "PPL_DISCOVERY", f"Missing or invalid teaching role for {ref}")
    for ref, anchors in found["anchors"].items():
        covered = {a for s in linked[ref] for a in s.get("anchors", [])}
        require(set(anchors) <= covered, "PPL_DISCOVERY", f"Uncovered source anchor at {ref}")

    math, results = found["math"], found["results"]
    require(math.keys() == results.keys(), "PPL_DISCOVERY",
            f"Unclassified mathematical results: {sorted(math.keys() ^ results.keys())[:8]}")
    states, proofs = {}, {}
    for key, entry in results.items():
        require(same_keys(entry, {"kind", "state", "proof"}) and isinstance(entry["kind"], str)
                and entry["kind"] in KINDS and identifiers([entry["state"], entry["proof"]]),
                "PPL_DISCOVERY", f"Classify statement and proof of {key}")
        for field, expected in (("state", states), ("proof", proofs)):
            name = entry[field]
            require(name not in expected and name in by and math[key] in by[name]["sources"],
                    "PPL_DISCOVERY", f"Missing or shared {field} of {key}")
            expected[name] = key
    for role, field, expected in (("define", "term", found["definitions"]),
                                  ("assume", "scope", found["assumptions"]),
                                  ("state", "result", states), ("prove", "result", proofs)):
        for records in (by, contract["obligations"]):
            _match(expected, {k: v.get(field) for k, v in records.items() if v["role"] == role}, role)

    blocks, bindings = found["blocks"], found["bindings"]
    require(not found["unscanned"], "PPL_TEX", f"Unscanned TeX companions: {found['unscanned'][:4]}")
    require(blocks.keys() == bindings.keys() and identifiers(list(bindings.values())), "PPL_TEX",
            f"Missing, extra or shared block bindings: {sorted(blocks.keys() ^ bindings.keys())[:8]}")
    for key, block in blocks.items():
        step = by.get(bindings[key])
        kind = block["kind"]
        require(step and step["role"] == ROLES[kind], "PPL_TEX", f"{key} requires {ROLES[kind]}")
        if kind in KINDS:
            result = step["result"]
            known = set(block["labels"]) & results.keys()
            require(results[result]["kind"] == kind and known <= {result},
                    "PPL_TEX", f"{key} disagrees with {result}", step)
        if "follows" in block:
            statement = by[bindings[block["follows"]]]
            require(step["result"] == statement["result"], "PPL_TEX",
                    f"{key} proves a different result from {block['follows']}", step)
    return {"sites": len(linked), "definitions": len(found["definitions"]),
            "assumptions": len(found["assumptions"]), "results": len(results),
            "kinds": dict(Counter(entry["kind"] for entry in results.values())),
            "proofs": len(proofs), "blocks": bindings,
            "locations": {step: blocks[key] for key, step in bindings.items()}}
