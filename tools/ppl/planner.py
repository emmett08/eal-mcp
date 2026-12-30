"""PPL/1 exact synthesis of a finite teaching sequence.

An edge orders its endpoints if both occur. A singleton cover makes a step
compulsory, even if that step has a cost. Providers must precede their users
via edges supplied by the caller. No manuscript strings enter solver syntax.
"""
from hashlib import sha256
import heapq
import re
import subprocess
import time

import routes


def _valid(nodes, edges, optional, cover):
    if not (isinstance(nodes, list) and 0 < len(nodes) <= 8192
            and all(isinstance(k, str) and k for k in nodes)
            and len(nodes) == len(set(nodes)) and isinstance(optional, dict)
            and isinstance(edges, (set, frozenset, list)) and len(edges) <= 131072
            and isinstance(cover, list) and len(cover) <= 131072):
        return False
    names = set(nodes)
    if not optional.keys() <= names or not all(type(v) is int and 0 <= v <= 10**9
                                                for v in optional.values()):
        return False
    if any(not isinstance(pair, tuple) or len(pair) != 2 or not all(
            isinstance(x, str) and x in names for x in pair) for pair in edges):
        return False
    remaining = 131072
    for group in cover:
        if not isinstance(group, (set, frozenset)) or len(group) > remaining or not group <= names:
            return False
        remaining -= len(group)
    return True


def _encode(nodes, edges, weights, cover):
    index = {name: i for i, name in enumerate(nodes)}
    lines = ["(set-logic QF_LIA)", "(set-option :produce-models true)"]
    terms = []
    for i, name in enumerate(nodes):
        lines += [f"(declare-const v{i} Bool)", f"(declare-const p{i} Int)"]
        if name in weights:
            terms.append(f"(ite v{i} {weights[name]} 0)")
        else:
            lines.append(f"(assert v{i})")
    # Strict ranks exist exactly when the induced graph is acyclic. Unrelated
    # steps may share a rank. Replay produces a total order without ties.
    for i, j in sorted((index[x], index[y]) for x, y in edges):
        lines.append(f"(assert (=> (and v{i} v{j}) (< p{i} p{j})))")
    for group in cover:
        choices = " ".join(f"v{i}" for i in sorted(index[x] for x in group))
        lines.append(f"(assert (or false {choices}))")
    lines.append("(define-fun cost () Int (+ 0 " + " ".join(terms) + "))")
    return "\n".join(lines) + "\n"


def _replay(response, nodes, edges, optional, cover):
    """Validate the selected nodes independently and choose a stable topological order."""
    if not isinstance(response, str) or not re.fullmatch(
            r"sat\s+\((?:\s*\(v[0-9]+\s+(?:true|false)\))+\s*\)", response):
        return None
    model = re.findall(r"\((v[0-9]+)\s+(true|false)\)", response)
    if len(model) != len(nodes) or set(dict(model)) != {f"v{i}" for i in range(len(nodes))}:
        return None
    flags = dict(model)
    selected = {name: i for i, name in enumerate(nodes) if flags[f"v{i}"] == "true"}
    if set(nodes) - selected.keys() - optional.keys() or any(group.isdisjoint(selected) for group in cover):
        return None
    degree = [0] * len(nodes)
    users = [[] for _ in nodes]
    for x, y in edges:
        if x in selected and y in selected:
            users[selected[x]].append(selected[y])
            degree[selected[y]] += 1
    ready = [i for i in selected.values() if degree[i] == 0]
    heapq.heapify(ready)
    order = []
    while ready:
        i = heapq.heappop(ready)
        order.append(nodes[i])
        for j in users[i]:
            degree[j] -= 1
            if degree[j] == 0:
                heapq.heappush(ready, j)
    return order if len(order) == len(selected) else None


def solve(nodes, edges, optional, cover, *, timeout_ms=10000):
    """Minimise optional cost, then optional count. Require an UNSAT strict lower bound.

    The result is an optimal order, proven infeasibility, or an explicit
    unknown/unavailable status. A timeout never certifies the best plan so far.
    """
    result = {"solver": "Z3", "status": "unknown", "queries": 0}
    if type(timeout_ms) is not int or not 0 < timeout_ms <= 2_147_483_647:
        return dict(result, reason="Invalid or exhausted Z3 budget")
    deadline = time.monotonic() + timeout_ms / 1000
    if not _valid(nodes, edges, optional, cover):
        return dict(result, reason="Malformed or oversized planning graph")

    # One unit of declared cost outweighs every possible tie-break difference.
    weights = {x: v * (len(optional) + 1) + 1 for x, v in optional.items()}
    base = _encode(nodes, edges, weights, cover)
    values = "(get-value (" + " ".join(f"v{i}" for i in range(len(nodes))) + "))\n"
    lower, upper = 0, sum(weights.values())
    best = None
    while True:
        # First seek any feasible order. Subsequent calls halve the remaining
        # integer interval. End only after excluding every cheaper solution.
        bound = upper + 1 if best is None else (lower + upper + 1) // 2
        query = base + f"(assert (< cost {bound}))\n(check-sat)\n"
        remaining = int((deadline - time.monotonic()) * 1000)
        if remaining <= 0:
            return dict(result, reason="Z3 time budget exhausted")
        result["queries"] += 1
        try:
            response = routes._query(query, values, remaining)
        except (subprocess.SubprocessError, OSError, AttributeError, UnicodeError):
            return dict(result, reason="Z3 invocation failed or timed out")
        if time.monotonic() >= deadline:
            return dict(result, reason="Z3 time budget exhausted")
        if response == "unavailable":
            return dict(result, status="unavailable", reason="Z3 unavailable")
        if response == "unsat":
            if best is None or bound == upper:
                result["sha256"] = sha256(query.encode()).hexdigest()
                if best is None:
                    return dict(result, status="infeasible")
                included = [x for x in best if x in optional]
                return dict(result, status="optimal", order=best, included=included,
                            cost=sum(optional[x] for x in included), lower_bound="unsat")
            lower = bound
            continue
        order = _replay(response, nodes, edges, optional, cover)
        if order is None:
            return dict(result, reason="No valid Z3 witness")
        value = sum(weights.get(x, 0) for x in order)
        if not lower <= value < bound:
            return dict(result, reason="Inconsistent Z3 cost witness")
        best, upper = order, value
