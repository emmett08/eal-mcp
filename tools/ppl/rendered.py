"""Bind each supplied edition to the plan and reconstruct its reverse index.

The PDF is identified by its bytes. Page counts, blocks, names and patterns
are supplied observations. Independently check extraction and actual pages.
"""
from contextlib import contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import stat


TYPED = {
    "definition": {"define"}, "assumption": {"assume"}, "theorem": {"state"},
    "proof": {"prove"}, "application": {"apply"}, "exercise": {"exercise", "transfer"},
    "transfer": {"transfer"}, "conclusion": {"conclude", "answer"},
    "question": {"question"}, "algorithm": {"procedure"},
}
REQUIRE_TYPED = {"define", "assume", "state", "prove", "apply", "exercise", "transfer", "conclude"}
GENERAL = {"paragraph", "figure", "caption", "equation", "list", "table", "note", "footnote", "pattern"}
SCHEMA = {"plan", "sha256", "page_count", "elements", "patterns"}


def _require(condition, message):
    if not condition:
        raise ValueError(message)


def _name(value):
    return isinstance(value, str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.:-]{0,127}", value)


def _text(value):
    return isinstance(value, str) and value.strip() not in {"", "-"} and value.isprintable()


def _unique(pairs):
    result = dict(pairs)
    _require(len(pairs) == len(result), "duplicate JSON key")
    return result


def _nonfinite(_):
    raise ValueError("non-finite JSON number")


@contextmanager
def _open(folder, name, limit):
    path = folder / name
    _require(not path.is_symlink() and path.is_file() and path.resolve().parent == folder,
             f"missing or unsafe {name}")
    flags = os.O_RDONLY | getattr(os, "O_NOFOLLOW", 0) | getattr(os, "O_BINARY", 0)
    with os.fdopen(os.open(path, flags), "rb") as stream:
        info = os.fstat(stream.fileno())
        _require(stat.S_ISREG(info.st_mode) and 0 < info.st_size <= limit, f"invalid size for {name}")
        yield stream


def _read(folder, name):
    limit = 2 * 1024 * 1024
    with _open(folder, name, limit) as stream:
        raw = stream.read(limit + 1)
    _require(len(raw) <= limit, f"{name} exceeds the size limit")
    obj = json.loads(raw.decode("utf-8"), object_pairs_hook=_unique, parse_constant=_nonfinite)
    _require(isinstance(obj, dict), f"{name} must be an object")
    return obj


def _pdf_digest(folder):
    limit = 64 * 1024 * 1024
    digest = sha256()
    with _open(folder, "output.pdf", limit) as stream:
        magic = stream.read(5)
        _require(magic == b"%PDF-", "expected a PDF header")
        digest.update(magic)
        remaining = limit - len(magic)
        while block := stream.read(65536):
            remaining -= len(block)
            _require(remaining >= 0, "PDF exceeds the size limit")
            digest.update(block)
    return digest.hexdigest()


def _edition(folder, digest, roles, names):
    inventory = _read(folder, "inventory.json")
    mapping = _read(folder, "mapping.json")
    _require(inventory.keys() == SCHEMA, "wrong inventory fields")
    _require(inventory["plan"] == digest, "stale plan digest")
    _require(inventory["sha256"] == _pdf_digest(folder), "stale PDF digest")
    count = inventory["page_count"]
    _require(type(count) is int and 1 <= count <= 100000, "invalid page_count")
    registry, blocks = inventory["patterns"], inventory["elements"]
    _require(isinstance(registry, dict) and len(registry) <= 1000, "invalid pattern registry")
    for key, label in registry.items():
        _require(_name(key) and _text(label) and names.setdefault(key, label) == label,
                 f"invalid or inconsistent registered pattern {key}")
    # Alternate IDs for one name must not evade the per-page restriction.
    _require(len({" ".join(s.casefold().split()) for s in names.values()}) == len(names),
             "repeated registered pattern name")
    _require(isinstance(blocks, dict) and 1 <= len(blocks) <= 10000, "invalid element inventory")
    _require(mapping.keys() == blocks.keys(), "mapping and inventory contain different elements")

    reverse = {key: [] for key in roles}
    notes, occurrences, places = set(), {}, set()
    for key, block in blocks.items():
        _require(_name(key) and isinstance(block, dict), f"invalid element {key}")
        kind, page = block.get("kind"), block.get("page")
        _require(isinstance(kind, str) and (kind in TYPED or kind in GENERAL), f"{key}: unknown kind")
        _require(type(page) is int and 1 <= page <= count, f"{key}: invalid physical page")
        targets = mapping[key]
        _require(isinstance(targets, list) and 0 < len(targets) <= len(roles)
                 and all(isinstance(t, str) and t in roles for t in targets)
                 and len(set(targets)) == len(targets), f"{key}: missing, repeated or unknown event")
        if kind == "definition":
            _require(len(targets) == 1, f"{key}: a definition must identify one event")
        for target in targets:
            _require(kind not in TYPED or roles[target] in TYPED[kind],
                     f"{key}: {kind} cannot discharge {target}")
            reverse[target].append(key)
        fields = {"kind", "page"}
        if kind == "pattern":
            fields |= {"pattern", "note"}
            pattern, note = block.get("pattern"), block.get("note")
            _require(_name(pattern) and pattern in registry, f"{key}: unknown pattern")
            _require((pattern, page) not in places, f"{key}: repeated {pattern} on page {page}")
            _require(_name(note) and note not in occurrences, f"{key}: missing or shared footnote")
            places.add((pattern, page))
            occurrences[note] = key
        elif kind == "footnote" and "pattern" in block:
            fields |= {"pattern", "name", "explanation"}
            pattern = block["pattern"]
            _require(_name(pattern) and pattern in registry and block.get("name") == registry[pattern]
                     and _text(block.get("explanation")), f"{key}: expected registered name and explanation")
            notes.add(key)
        _require(block.keys() == fields, f"{key}: unexpected or missing fields")
    _require(notes == occurrences.keys(), "missing or orphaned rhetorical footnote")
    for note, key in occurrences.items():
        _require(all(blocks[note][k] == blocks[key][k] for k in ("page", "pattern"))
                 and set(mapping[note]) == set(mapping[key]), f"{key}: mismatched footnote {note}")
    for key, sources in reverse.items():
        role = roles[key]
        kinds = {blocks[block]["kind"] for block in sources}
        _require(kinds - {"pattern", "footnote"}, f"{key}: no teaching block")
        if role in REQUIRE_TYPED:
            _require(any(role in TYPED.get(k, ()) for k in kinds), f"{key}: no typed block for {role}")
    return {"sha256": inventory["sha256"], "page_count": count, "elements": len(blocks),
            "patterns": len(places), "reverse": reverse, "mapping": mapping}


def check(root, editions, plan_digest, steps):
    """Check one inventory and element-to-event map per declared edition."""
    _require(isinstance(editions, list) and 1 <= len(editions) <= 16
             and all(isinstance(e, str) and re.fullmatch(r"[A-Za-z][A-Za-z0-9_-]{0,63}", e)
                     for e in editions)
             and len({e.casefold() for e in editions}) == len(editions), "invalid editions")
    _require(isinstance(plan_digest, str) and re.fullmatch(r"[a-f0-9]{64}", plan_digest),
             "expected a SHA-256 plan digest")
    roles = {step["id"]: step["role"] for step in steps}
    _require(roles and len(roles) == len(steps), "empty plan or duplicate identifiers")
    names, result = {}, {}
    root = Path(root)
    _require(not root.is_symlink(), "unsafe edition root")
    try:
        root = root.resolve(strict=True)
    except (OSError, RuntimeError) as exc:
        raise ValueError("missing or unreadable edition root") from exc
    for edition in editions:
        folder = root / edition
        try:
            _require(folder.is_dir() and not folder.is_symlink()
                     and folder.resolve() == folder, "missing or unsafe directory")
            result[edition] = _edition(folder, plan_digest, roles, names)
        except (OSError, RuntimeError) as exc:
            raise ValueError(f"{edition}: unreadable or excessively nested input") from exc
        except ValueError as exc:
            raise ValueError(f"{edition}: {exc}") from exc
    return result
