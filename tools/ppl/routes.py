"""PPL/1 route checks on ordered, name-resolved steps and forward shortcuts.

The default successor is always allowed. A shortcut adds another choice. A
revision records a durable change. All other events inherit their active
prerequisites. A historical reference requires a past visit only. The
checker computes guaranteed availability at each join. The separate SMT query
asks whether any single route violates an obligation. Neither checks learning.
"""
from collections import defaultdict
import ctypes
import ctypes.util
from hashlib import sha256
import re
import shutil
import subprocess
import time


def analyse(steps, imports, optional, shortcuts):
    """Intersect active and historical facts, retain possible expiries for review."""
    jumps = defaultdict(list)
    for start, end in shortcuts:
        jumps[start].append(end)
    # Inputs of steps that can be reached by jumping over part of the text.
    joins = {}
    seen, active, possible = set(imports), set(imports), set(imports)
    users = defaultdict(set)
    issues, expired = [], {}
    for step in steps:
        name = step["id"]
        if name in joins:
            visited, required, available = joins.pop(name)
            seen &= visited
            active &= required
            possible |= available

        before = len(issues)
        needs = set(step["needs"])
        remove = set(step.get("withdraw", []))
        for kind, missing, message in (
            ("WITHDRAW", remove - active, "cannot withdraw an inactive prerequisite"),
            ("NEED", needs - active - remove, "prerequisite unavailable on a route"),
            ("HISTORY", set(step.get("history", [])) - seen, "unvisited on a route"),
        ):
            for target in sorted(missing):
                issues.append({"code": "PPL_ROUTE_" + kind, "step": name,
                               "message": f"{message}: {target}"})

        if step["role"] == "revise":
            # Follow the reverse use graph, including consequences with several
            # prerequisites. A withdrawn assumption invalidates each such use.
            pending = list(remove)
            while pending:
                for child in users[pending.pop()]:
                    if child not in remove:
                        remove.add(child)
                        pending.append(child)
            expired[name] = sorted(possible & remove)
            active -= remove
            possible -= remove
        else:
            for item in needs:
                users[item].add(name)

        seen.add(name)
        if len(issues) == before:
            active.add(name)
        possible.add(name)
        for end in jumps[name]:
            if end in joins:
                visited, required, available = joins[end]
                visited &= seen
                required &= active
                available |= possible
            else:
                joins[end] = (seen.copy(), active.copy(), possible.copy())

    for step in steps:
        name = step["id"]
        if name not in optional and name not in seen:
            issues.append({"code": "PPL_ROUTE_SKIPPED", "step": name,
                           "message": "a route omits this required step"})
    return {"issues": issues, "expired": expired, "active": sorted(active)}


def smt(steps, imports, optional, shortcuts):
    """Existential counterexample. Only generated indices enter solver syntax.

    r_i denotes a visit. A visited step chooses successor 0 (next) or a
    numbered shortcut. Derive each fact's transitive support *forwards*,
    independently of the reverse invalidation traversal above. Only premises
    mentioned in withdrawals can affect this test.
    """
    position = {step["id"]: i for i, step in enumerate(steps)}
    targets = {key for step in steps for key in step.get("withdraw", [])}
    support = {key: {key} for key in targets}
    choices = defaultdict(list)
    for start, end in shortcuts:
        choices[position[start]].append(position[end])
    incoming = defaultdict(list)
    lines = ["; PPL/1. r0, r1, ... follow source order. SAT means an invalid route.",
             "(set-logic QF_LIA)", "(set-option :produce-models true)"]
    bad, revisions = set(), []
    for i, step in enumerate(steps):
        name = step["id"]
        lines.append(f"(declare-const r{i} Bool)")
        arrival = "true" if not i else "(or " + " ".join(incoming[i]) + ")"
        lines.append(f"(assert (= r{i} {arrival}))")
        if choices[i]:
            lines.append(f"(declare-const c{i} Int)")
            lines.append(f"(assert (and (<= 0 c{i}) (<= c{i} {len(choices[i])})))")
            for j, dest in enumerate([i + 1] + choices[i]):
                incoming[dest].append(f"(and r{i} (= c{i} {j}))")
        else:
            incoming[i + 1].append(f"r{i}")

        if name not in optional:
            bad.add(f"(not r{i})")
        live = set(step["needs"]) | set(step.get("withdraw", []))
        for key in live | set(step.get("history", [])):
            source = position.get(key, -1)
            if source >= i or (source < 0 and key not in imports):
                bad.add(f"r{i}")
            elif source >= 0:
                bad.add(f"(and r{i} (not r{source}))")
            if key in live and key in support:
                for rev, gone in revisions:
                    if source < rev and not gone.isdisjoint(support[key]):
                        bad.add(f"(and r{i} r{rev})")

        if step["role"] == "revise":
            revisions.append((i, set(step.get("withdraw", []))))
        else:
            for key in step["needs"]:
                if key in support:
                    support.setdefault(name, set()).update(support[key])

    lines.append("(assert (or false\n  " + "\n  ".join(sorted(bad)) + "))")
    lines.append("(check-sat)")
    return "\n".join(lines) + "\n"


def _library(lib, query, values):
    """Run the same SMT-LIB on machines that package libz3 without a CLI."""
    ptr, string = ctypes.c_void_p, ctypes.c_char_p

    def function(name, result, *types):
        func = getattr(lib, "Z3_" + name)
        func.restype, func.argtypes = result, types
        return func

    run = function("eval_smtlib2_string", string, ptr, string)
    clean = function("del_context", None, ptr)
    create = function("mk_context", ptr, ptr)
    dispose = function("del_config", None, ptr)
    config = function("mk_config", ptr)()
    try:
        context = create(config)
    finally:
        dispose(config)
    try:
        # Return parser errors as text rather than exiting the calling process.
        function("set_error_handler", None, ptr, ptr)(context, None)
        answer = run(context, query.encode()).decode().strip()
        if answer == "sat":
            answer += "\n" + run(context, values.encode()).decode().strip()
        return answer
    finally:
        clean(context)


def _query(query, values, timeout_ms):
    deadline = time.monotonic() + timeout_ms / 1000
    query = f"(set-option :timeout {timeout_ms})\n" + query
    executable = shutil.which("z3")
    if executable:
        def run(text):
            return subprocess.run([executable, "-in", "-smt2"], input=text, text=True,
                                  timeout=max(0, deadline - time.monotonic()),
                                  capture_output=True, check=True).stdout.strip()
        # Ask for a model only if it exists. An unconditional get-value would
        # make Z3 exit with an error for an unsatisfiable query.
        status = run(query)
        return run(query + values) if status == "sat" else status

    library = ctypes.util.find_library("z3")
    if library:
        return _library(ctypes.CDLL(library), query, values)
    try:
        import z3
    except ImportError:
        return "unavailable"
    context = z3.Context()
    execute = z3.z3core.Z3_eval_smtlib2_string
    try:
        status = execute(context.ref(), query).strip()
        if status == "sat":
            status += "\n" + execute(context.ref(), values).strip()
        return status
    except z3.Z3Exception:
        return "unknown"


def solve(steps, imports, optional, shortcuts, timeout_ms=10000):
    """Return a concrete failing route, finite exclusion, or no verified result."""
    if type(timeout_ms) is not int or not 0 < timeout_ms <= 2_147_483_647:
        return {"status": "unknown", "reason": "invalid or exhausted Z3 budget"}
    query = smt(steps, imports, optional, shortcuts)
    expected = [f"r{i}" for i in range(len(steps))]
    values = "(get-value (" + " ".join(expected) + "))\n"
    result = {"solver": "Z3", "sha256": sha256(query.encode()).hexdigest()}
    try:
        response = _query(query, values, timeout_ms)
    except subprocess.TimeoutExpired:
        return dict(result, status="unknown", reason="Z3 time budget exhausted")
    except (subprocess.SubprocessError, OSError, AttributeError, UnicodeError):
        return dict(result, status="unknown", reason="Z3 invocation failed")
    if response in {"unsat", "unknown", "unavailable"}:
        return dict(result, status=response)
    if re.fullmatch(r"sat\s+\((?:\s*\(r[0-9]+\s+(?:true|false)\))+\s*\)", response):
        model = re.findall(r"\((r[0-9]+)\s+(true|false)\)", response)
        if len(model) == len(expected) and set(dict(model)) == set(expected):
            picks = dict(model)
            path = [i for i, key in enumerate(expected) if picks[key] == "true"]
            edges = {tuple(edge) for edge in shortcuts}
            if path and path[0] == 0 and path[-1] == len(steps) - 1 and all(
                    b == a + 1 or (steps[a]["id"], steps[b]["id"]) in edges
                    for a, b in zip(path, path[1:])):
                route = [steps[i]["id"] for i in path]
                return dict(result, status="sat", route=route)
    return dict(result, status="unknown", reason="missing or malformed Z3 response")
