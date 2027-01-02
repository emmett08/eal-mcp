"""Join typed editorial facts with CLIPS and test Boolean contracts with Z3.

The caller supplies facts for one source revision. Each check starts with a
fresh RETE network, so a removed premise cannot survive into the next pass.
The slots in rules.clp are the public row schema. `site` identifies one use
or inference, and `rank` orders definitions and uses across chapters. Expand
composites into uses of their constituents. Represent each occurrence by
one examples row, one notes row and one repairs row per corrective sentence.
Use a separate pages row for every occurrence in each rendered edition.

The optional proofs table contains the keyword arguments of prove(). It
checks explicitly supplied semantic contracts, never arbitrary prose.
"""

from collections import defaultdict
import re
from pathlib import Path

import clips
import z3


def _formula(source, atoms):
    """Parse the Boolean grammar without evaluating supplied source code."""
    if not isinstance(source, str) or len(source) > 8192:
        raise ValueError("Expected a Boolean formula of at most 8192 characters")
    tokens = iter(re.findall(r"[a-zA-Z_][a-zA-Z0-9_.:-]*|\S", source))
    functions = {"and": z3.And, "or": z3.Or, "not": z3.Not,
                 "implies": z3.Implies, "iff": lambda a, b: a == b}

    def parse(depth):
        if depth > 64:
            raise ValueError("Formula nested too deeply")
        word = next(tokens, "")
        if word == "true" or word == "false":
            return z3.BoolVal(word == "true")
        if not re.fullmatch(r"[a-zA-Z_][a-zA-Z0-9_.:-]*", word):
            raise ValueError(f"Expected an atom or connective, found {word!r}")
        if word not in functions:
            if word not in atoms:
                atoms[word] = z3.Bool(word)
            return atoms[word]
        if next(tokens, "") != "(":
            raise ValueError(f"Expected '(' after {word}")
        args = [parse(depth + 1)]
        while (delimiter := next(tokens, "")) == ",":
            args.append(parse(depth + 1))
        if delimiter != ")":
            raise ValueError(f"Missing ')' after {word} arguments")
        fixed = {"not": 1, "implies": 2, "iff": 2}
        if (word in fixed and len(args) != fixed[word]) or (
                word not in fixed and len(args) < 2):
            raise ValueError(f"Wrong number of arguments to {word}")
        return functions[word](*args)

    result = parse(0)
    if next(tokens, None) is not None:
        raise ValueError("Unexpected token after complete formula")
    return result


def prove(site, expected, actual, assumptions=(), actual_assumptions=None):
    """Return counterexamples to a proposed correction of a formal claim.

    Expressions admit named Boolean atoms, true, false, and(a,b,...),
    or(a,b,...), not(a), implies(a,b) and iff(a,b). The contract compares
    the intended claim with the correction under separately asserted
    premises. Supply actual_assumptions to check changed premises too.
    An inconsistent scope can never discharge a proof obligation.
    """
    if not isinstance(site, str) or not site.strip():
        raise ValueError("A proof needs a site")
    atoms = {}

    def scope(items):
        if not isinstance(items, (list, tuple)):
            raise ValueError("Expected a list of assumptions")
        return z3.And(*[_formula(item, atoms) for item in items])

    left, right = _formula(expected, atoms), _formula(actual, atoms)
    before = scope(assumptions)
    after = before if actual_assumptions is None else scope(actual_assumptions)
    solver = z3.Solver()
    solver.set(timeout=2000)

    def issue(code, message, witness=False):
        if witness:
            model = solver.model()
            values = [f"{name}={model.eval(atoms[name], model_completion=True)}"
                      for name in sorted(atoms)]
            message += " Counterexample " + ", ".join(values) + "." if values else ""
        return [dict(site=site, code=code, message=message)]

    for description, hypotheses in (("source", before), ("revision", after)):
        result = solver.check(hypotheses)
        if result == z3.unknown:
            return issue("PROOF_UNKNOWN", solver.reason_unknown())
        if result == z3.unsat:
            return issue("PROOF_INCONSISTENT", f"The {description} assumptions are inconsistent.")
    obligations = [(z3.Xor(before, after), "PROOF_SCOPE", "The revision changes the assumptions."),
                   (z3.And(before, z3.Xor(left, right)), "PROOF_CHANGED",
                    "The correction differs from the intended claim.")]
    for test, code, message in obligations:
        result = solver.check(test)
        if result == z3.unknown:
            return issue("PROOF_UNKNOWN", solver.reason_unknown())
        if result == z3.sat:
            return issue(code, message, witness=True)
    return []


def _load(env, facts):
    """Assert typed values directly. Never interpolate manuscript text into CLIPS."""
    templates = {t.name: (t, {s.name: s.types[0] for s in t.slots})
                 for t in env.templates() if t.name != "issue"}
    for name, rows in facts.items():
        if not isinstance(rows, list):
            raise ValueError(f"Expected a list of {name} facts")
        if name == "proofs":
            continue
        if name not in templates:
            raise ValueError(f"Unknown fact table {name!r}")
        template, fields = templates[name]
        for i, row in enumerate(rows):
            if not isinstance(row, dict) or row.keys() != fields.keys():
                raise ValueError(f"Expected {name}[{i}] fields {sorted(fields)}")
            data = {}
            for field, kind in fields.items():
                x = row[field]
                position = f"{name}[{i}].{field}"
                if kind == "INTEGER":
                    if type(x) is not int or not 0 <= x < 2**63 - 1:
                        raise ValueError(f"Expected a nonnegative integer at {position}")
                else:
                    if field == "page" and type(x) is int:
                        x = str(x)
                    if not isinstance(x, str) or "\0" in x:
                        raise ValueError(f"Expected text at {position}")
                    if not x.strip() or x.strip() == "-":
                        if name != "quantifiers" or field in ("site", "kind"):
                            raise ValueError(f"Missing value at {position}")
                        x = ""
                data[field] = x
            template.assert_fact(**data)


def definition_graph(facts):
    """Associate uses with the term declared at their site.

    A site with several successive definitions must give each use the rank
    immediately before or at its own declaration. A use following the final
    declaration at that site has no enclosing declaration.
    """
    graph = {}
    sites = defaultdict(list)
    for row in facts.get("definitions", ()):
        sites[row["site"]].append((row["rank"], row["term"]))
        graph[row["term"]] = set()
    for rows in sites.values():
        rows.sort()
    for row in facts.get("uses", ()):
        owners = sites.get(row["site"], ())
        if not owners:
            continue
        owner = owners[0] if len(owners) == 1 else next(
            (item for item in owners if item[0] >= row["rank"]), None)
        if owner:
            graph[owner[1]].add(row["term"])
    return graph


def cycles(graph):
    """Yield paths ending in a repeated term. No recursion limit on long chains."""
    done = set()
    for start in sorted(graph):
        if start in done:
            continue
        active = {start: 0}
        path = [start]
        stack = [iter(sorted(graph[start]))]
        while stack:
            item = next(stack[-1], None)
            if item is None:
                stack.pop()
                last = path.pop()
                del active[last]
                done.add(last)
            elif item in active:
                yield path[active[item]:] + [item]
            elif item not in done and item in graph:
                active[item] = len(path)
                path.append(item)
                stack.append(iter(sorted(graph[item])))


def check(facts: dict[str, list[dict]]) -> list[dict]:
    """Check one snapshot. An empty result applies only to the facts supplied."""
    env = clips.Environment()
    env.load(str(Path(__file__).with_suffix(".clp")))
    # Preserve duplicate declarations and markers for cardinality tests.
    env.fact_duplication = True
    _load(env, facts)
    env.run()
    issues = [dict(fact) for fact in env.facts() if fact.template.name == "issue"]
    owners = {row["term"]: row["site"] for row in facts.get("definitions", ())}
    for cycle in cycles(definition_graph(facts)):
        issues.append(dict(site=owners[cycle[0]], code="DEF_CYCLE",
                           message="Circular definition dependency " + " → ".join(cycle)))
    for row in facts.get("proofs", []):
        issues.extend(prove(**row))
    return sorted(issues, key=lambda r: (r["site"], r["code"], r["message"]))
