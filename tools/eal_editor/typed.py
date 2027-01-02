"""Complete-inventory checks on top of the partial fact API in rules.py.

Supply the independent contract separately from extracted rows. The checks
detect missing, extra and contradictory bindings. The caller must check that
each cited passage actually states the proposition attributed to it.
"""
from collections import defaultdict

from . import rules


def _text(value):
    return (isinstance(value, str) and "\0" not in value and value.strip().casefold()
            not in {"", "-", "?", "todo", "tbd", "pending"})


def _strings(items):
    return isinstance(items, (tuple, list)) and all(map(_text, items))


def _pair(value):
    return _strings(value) and len(value) == 2


def _issue(site, code, message):
    return dict(site=site, code=code, message=message)


def _ordered(issues):
    return sorted(issues, key=lambda r: (r["site"], r["code"], r["message"]))


def check_definitions(facts, *, expected, components=None):
    """Check term → owner and required term → list of prerequisites.

    Use distinct term identifiers for separate senses. A composite can
    depend on an earlier composite. Check each direct edge against the
    declarations, so a broken path is reported at its first missing link.
    """
    if not (isinstance(expected, dict) and expected
            and all(_text(k) and _text(v) for k, v in expected.items())):
        raise ValueError("Supply an independent inventory of term owners")
    components = {} if components is None else components
    if not (isinstance(components, dict) and all(
            term in expected and _strings(deps) and deps and len(set(deps)) == len(deps)
            for term, deps in components.items())):
        raise ValueError("Identify each composite and its distinct prerequisites")
    issues = rules.check(facts)
    owners = {row["term"]: row["site"] for row in facts.get("definitions", ())}
    for term, site in expected.items():
        if term not in owners:
            issues.append(_issue(site, "DEF_MISSING", f"No declaration for {term}."))
        elif owners[term] != site:
            issues.append(_issue(site, "DEF_OWNER", f"The declaration of {term} moved to {owners[term]}."))
    for term in owners.keys() - expected.keys():
        issues.append(_issue(owners[term], "DEF_EXTRA", f"Unregistered declaration of {term}."))
    graph = rules.definition_graph(facts)
    for term, required in components.items():
        for dep in required:
            if dep not in expected or dep not in graph.get(term, set()):
                issues.append(_issue(expected[term], "DEF_COMPONENT",
                                     f"{term} requires a registered dependency on {dep}."))
    return _ordered(issues)


_CLAIM = {"predicate", "source", "expressed", "subject", "object", "arguments", "grounds", "quantifiers"}
_QUANTIFIER = {"kind", "domain", "witness", "dependencies", "nonempty", "counterexample", "explanation"}
_REGISTER = {"signatures", "transitions", "required", "requires", "allowed"}
_WITNESS = {"exists_forall": "uniform", "forall_exists": "pointwise"}


def _complete(claim):
    if not (isinstance(claim, dict) and claim.keys() == _CLAIM
            and all(_text(claim[k]) for k in ("predicate", "source", "expressed", "grounds"))
            and _pair(claim["subject"]) and _pair(claim["object"])
            and isinstance(claim["arguments"], dict)
            and all(_text(k) and _text(v) for k, v in claim["arguments"].items())
            and isinstance(claim["quantifiers"], list)):
        return False
    return all(isinstance(q, dict) and q.keys() == _QUANTIFIER and all(map(_text, q.values()))
               for q in claim["quantifiers"])


def _contract(expected, guards, layers, quantifiers):
    if not (isinstance(expected, dict) and expected and isinstance(guards, dict)
            and guards.keys() <= expected.keys() and _strings(layers) and layers
            and len(set(layers)) == len(layers) and isinstance(quantifiers, dict)
            and quantifiers.keys() <= expected.keys() and all(map(_strings, quantifiers.values()))):
        raise ValueError("Identify the expected claims, guard types and representation layers")
    for key, rule in expected.items():
        if not (_text(key) and isinstance(rule, (list, tuple)) and len(rule) == 3
                and _text(rule[0]) and _text(rule[1]) and isinstance(rule[2], str)):
            raise ValueError("Expected predicate, branch and ordered parent identifiers")
        parents = rule[2].split()
        roles = guards.get(key, ())
        if not (_strings(roles) and len(roles) == len(parents[1:])
                and len(set(parents)) == len(parents) and set(parents) <= expected.keys()):
            raise ValueError(f"Check parent identities and guard types for {key}")


def _claim_facts(facts, key, claim):
    op = claim["predicate"]
    facts["predicates"].append(dict(site=key, predicate=op, subject=claim["subject"][0],
                                    object=claim["object"][0], result=claim["expressed"]))
    facts["origins"].append(dict(site=key, status=claim["source"], predicate=op))
    for role in claim["arguments"]:
        facts["arguments"].append(dict(site=key, argument=role))
    for q in claim["quantifiers"]:
        facts["quantifiers"].append(dict(site=key, **{k: q[k] for k in
            ("kind", "domain", "witness", "nonempty", "explanation")}))


def _quantifiers(claim, expected, allowed, flag):
    qs = claim["quantifiers"]
    if [q["kind"] for q in qs] != list(expected):
        flag("CLAIM_QUANTIFIERS", "The required quantifiers or their order changed.")
    if qs and not allowed:
        flag("CLAIM_QUANTIFIERS", "Supply the registry of admissible quantifier domains.")
    for q in qs:
        mode = _WITNESS.get(q["kind"])
        if mode and q["dependencies"] != mode:
            flag("QUANT_WITNESS", f"{q['kind']} requires a {mode} witness.")
    if [q["kind"] for q in qs] == ["exists", "forall"]:
        existence, bound = qs
        if ("cases" in claim["arguments"] and
                any(q["domain"] != claim["arguments"]["cases"] for q in qs)):
            flag("QUANT_SCOPE", "Both quantifiers must concern the cases in the argument.")
        if existence["nonempty"] != bound["nonempty"]:
            flag("QUANT_DOMAIN", "The quantifiers disagree about the existence of cases.")
        if existence["explanation"].strip().casefold() == bound["explanation"].strip().casefold():
            flag("QUANT_PURPOSE", "Explain why the argument needs each quantifier.")


def check_claims(registers, records, *, expected, layers, guards=None, quantifiers=None):
    """Verify complete derivations and status at each representation.

    expected maps each ID to (predicate, branch, space-separated parent IDs).
    The first parent supplies the source status. guards gives the expected
    statuses of further parents in order. A root must state its grounds and
    retain its initial status. Specify a claim's exact quantifier sequence
    for optional forms. The default is the predicate's required sequence
    or no quantifiers if the predicate has no requirements.
    Each layer has a [locator, quotation] binding and an entry in stages.
    """
    guards = {} if guards is None else guards
    quantifiers = {} if quantifiers is None else quantifiers
    _contract(expected, guards, layers, quantifiers)
    if not (isinstance(registers, dict) and registers.keys() <= _REGISTER
            and registers.get("signatures") and registers.get("transitions")
            and isinstance(records, (list, tuple))):
        raise ValueError("Supply independent signatures, transitions and a sequence of claims")
    if not all(isinstance(rows, list) and all(isinstance(row, dict) for row in rows)
               for rows in registers.values()):
        raise ValueError("Each register must contain a list of fact rows")
    facts = defaultdict(list, {k: list(v) for k, v in registers.items()})
    required, kinds = defaultdict(set), defaultdict(list)
    for row in facts["required"]:
        required[row["predicate"]].add(row["argument"])
    for row in facts["requires"]:
        kinds[row["predicate"]].append(row["kind"])
    issues, seen, dependencies, claims = [], set(), {}, {}
    for record in records:
        if not isinstance(record, dict) or not _text(record.get("id")):
            raise ValueError("Each claim needs a unique identifier")
        key = record["id"]

        def flag(code, reason):
            issues.append(_issue(key, code, reason))

        if key not in expected:
            flag("CLAIM_EXTRA", "No matching claim in the independent inventory.")
            continue
        if key in seen:
            flag("CLAIM_DUPLICATE", "Repeated derivation identifier.")
            continue
        seen.add(key)
        op, branch, parent_ids = expected[key]
        parents = record.get("parents")
        if not _strings(parents) or list(parents) != parent_ids.split():
            flag("CLAIM_PREMISES", "The required premises or their roles have changed.")
        if _strings(parents):
            dependencies[key] = list(parents)
        if record.get("branch") != branch:
            flag("CLAIM_BRANCH", "The inference concerns another case or model.")
        claim = record.get("type")
        if not _complete(claim):
            flag("CLAIM_INCOMPLETE", "Give the typed predicate, arguments, grounds, quantifiers and conclusion.")
            continue
        claims[key] = claim
        _claim_facts(facts, key, claim)
        if claim["predicate"] != op:
            flag("CLAIM_PREDICATE", f"Expected the predicate {op}.")
        if claim["arguments"].keys() != required[op]:
            flag("CLAIM_ARGUMENTS", "The named arguments differ from the predicate signature.")
        _quantifiers(claim, quantifiers.get(key, kinds[op]), facts["allowed"], flag)
        stages = record.get("stages")
        if not isinstance(stages, dict) or stages.keys() != set(layers):
            flag("CLAIM_LAYERS", "Every required representation needs a status.")
        for layer in layers:
            if not _pair(record.get(layer)):
                flag("CLAIM_BINDING", f"Supply the locator and clause at {layer}.")
            if isinstance(stages, dict) and stages.get(layer) != claim["expressed"]:
                flag("STATUS_CHANGED", f"The status at {layer} must remain {claim['expressed']}.")
    for key in expected.keys() - seen:
        issues.append(_issue(key, "CLAIM_MISSING", "Expected derivation is absent."))
    for path in rules.cycles(dependencies):
        issues.append(_issue(path[0], "CLAIM_CYCLE", "Circular support " + " → ".join(path)))
    for key, claim in claims.items():
        parent_ids = expected[key][2].split()
        if not parent_ids and claim["source"] != claim["expressed"]:
            issues.append(_issue(key, "STATUS_ORIGIN", "A change of status needs a source claim."))
        if "source_ref" in claim["arguments"] and (
                not parent_ids or claim["arguments"]["source_ref"] != parent_ids[0]):
            issues.append(_issue(key, "CLAIM_REFERENCE", "Identify the premise being restated."))
        for parent, status in zip(parent_ids, [claim["source"], *guards.get(key, ())]):
            if parent not in claims:
                issues.append(_issue(key, "CLAIM_PARENT", f"Missing complete premise {parent}."))
            elif claims[parent]["expressed"] != status:
                issues.append(_issue(key, "STATUS_PARENT", f"Premise {parent} must have status {status}."))
    return _ordered(issues + rules.check(facts))
