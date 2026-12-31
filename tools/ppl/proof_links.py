"""Contracted theorem reuse across PPL chapters. No file access or theorem inference."""
import re

from core import SHA, fingerprint, identifiers, phrases, require, resolved, same_keys


def use_version(item, step, use, by):
    """Changing any consumer meaning requires a new instantiation review."""
    review = {k: v for k, v in use["review"].items() if k != "sha256"}
    premises = {k: by[x["step"]]["text"] for k, x in use["hypotheses"].items()}
    return fingerprint([item["provider"], item["result"], item["sha256"],
                        step["id"], step["result"], step["text"], step["sources"],
                        use["warrant"], use["substitution"], use["hypotheses"], premises, review])


def _review(item, step, use, by, plan):
    review = use["review"]
    proof = step["role"] == "prove"
    require(same_keys(review, {"kind", "scope", "consumer", "result", "domains",
                               "standing", "challenge", "sha256"})
            and review["consumer"] == plan + "." + step["id"]
            and review["result"] == step["result"]
            and review["kind"] == ("specialisation" if proof else "application")
            and review["scope"] == ("general" if proof else step["scope"])
            and same_keys(review["domains"], use["substitution"])
            and all(map(resolved, review["domains"].values()))
            and same_keys(review["standing"], use["hypotheses"])
            and phrases(review["challenge"]),
            "PPL_PROOF_SCOPE", "Check the domain and direction of the mathematical use", step)
    for name, basis in use["hypotheses"].items():
        # A general proof can carry a hypothesis. A supported local use
        # must establish it from current evidence or a derivation.
        status = review["standing"][name]
        key = basis["step"]
        if proof:
            expected = "symbolic" if by[key]["role"] == "assume" else "derived"
        else:
            mode = step["premises"][key].partition(":")[0]
            expected = {"measured": "current", "cited": "current", "derived": "derived",
                        "simulation": "conditional", "stipulated": "conditional",
                        "open": "open"}[mode]
        require(status == expected and (status != "open" or step.get("status") == "conditional"),
                "PPL_PROOF_STANDING", f"Check applicability and expiry of {name}", step)
    require(review["sha256"] == use_version(item, step, use, by), "PPL_PROOF_REVIEW",
            "The substitution, conclusion or its support has changed. Reassess this use.", step)


def local(contract, graph, proofs, states):
    """Check consumer obligations independently of the supplying chapter."""
    imports = contract.get("proof_imports", {})
    exports = contract.get("proof_exports", {})
    by = {s["id"]: s for s in graph.steps}
    require(isinstance(exports, dict) and imports.keys() <= graph.imports
            and imports.keys().isdisjoint(proofs),
            "PPL_PROOF_IMPORT", "Proof aliases must be distinct imports, separate from local results")
    for key, interface in exports.items():
        require(key in by and by[key]["role"] == "prove"
                and same_keys(interface, {"parameters", "hypotheses"})
                and identifiers(interface["parameters"]) and identifiers(interface["hypotheses"]),
                "PPL_PROOF_EXPORT", f"Specify parameters and hypothesis events for proof {key}")
        proof = by[key]
        statement = by[states[proof["result"]]]
        assumptions = {n for n in proof["needs"] + statement["needs"]
                       if n in by and by[n]["role"] == "assume"}
        require(set(interface["hypotheses"]) == assumptions,
                "PPL_HYPOTHESES", f"Name exactly the direct assumptions of {key}", proof)

    for alias, item in imports.items():
        require(same_keys(item, {"provider", "result", "sha256", "uses"})
                and phrases(item["provider"]) and item["provider"].count(".") == 1
                and phrases(item["result"]) and isinstance(item["sha256"], str)
                and SHA.fullmatch(item["sha256"]) and isinstance(item["uses"], dict)
                and item["uses"], "PPL_PROOF_IMPORT", f"Incomplete proof import {alias}")
        uses = {s["id"] for s in graph.steps if alias in s["needs"] and s["role"] in {"prove", "apply"}}
        for step in graph.steps:
            if step["role"] == "state" and alias in step["needs"]:
                require(proofs[step["result"]] in uses, "PPL_PROOF_USE",
                        f"Bind {alias} on the proof as well as the statement", step)
        require(same_keys(item["uses"], uses), "PPL_PROOF_USE", f"Check actual uses of {alias}")
        for key, use in item["uses"].items():
            step = by[key]
            fields = {"substitution", "hypotheses", "warrant"}
            require((same_keys(use, fields) or same_keys(use, fields | {"review"}))
                    and isinstance(use["substitution"], dict) and all(map(resolved, use["substitution"].values()))
                    and isinstance(use["hypotheses"], dict) and phrases(use["warrant"])
                    and re.fullmatch(r"eto:[a-z][a-z0-9-]*\.W[1-9][0-9]*", use["warrant"])
                    and use["warrant"] in step["sources"]
                    and ("plan" not in contract or
                         use["warrant"].partition(".")[0] == "eto:" + contract["plan"]),
                    "PPL_PROOF_USE", f"Bind the substitution, hypotheses and local ETO warrant of {alias}", step)
            for name, basis in use["hypotheses"].items():
                require(same_keys(basis, {"step", "reason"}) and resolved(basis["reason"])
                        and phrases(basis["step"]) and basis["step"] in step["needs"]
                        and basis["step"] in by and basis["step"] not in graph.optional
                        and by[basis["step"]]["role"] in {"assume", "evidence", "derive", "prove"}
                        and (step["role"] != "apply" or basis["step"] in step["premises"]),
                        "PPL_HYPOTHESES", f"Require and justify the local basis of {alias}.{name}", step)
            if "review" in use:
                _review(item, step, use, by, contract.get("plan", ""))
            elif step.get("status") == "supported":
                require(False, "PPL_PROOF_STANDING",
                        "A supported application needs reviewed current evidence", step)


def version(provider, proof, statement, result, interface, imports, events):
    """Pin both taught texts, indexed mathematics, formal inputs and upstream proof bindings."""
    premises = {name: events[name]["text"] for name in interface["hypotheses"]}
    return fingerprint(dict(premises=premises, provider=provider, proof=proof["text"], statement=statement["text"],
                            result=result, interface=interface, imports=imports))


def bind(chapters, links):
    """An entry skill or general definition cannot discharge a typed proof requirement."""
    if not any("proof_imports" in ch["requirements"] or "proof_exports" in ch["requirements"]
               for ch in chapters.values()):
        return
    for name, chapter in chapters.items():
        expected = chapter["requirements"].get("proof_imports", {})
        results = chapter["index"][2]
        # Entry skills are explicit background assumptions. Never resolve a
        # named mathematical prerequisite to another chapter's definition.
        for _, prior in results.values():
            for alias in set(prior) & chapter["graph"].imports:
                if name + "." + alias in links:
                    require(alias in expected, "PPL_PROOF_IMPORT", f"Untyped proof dependency {name}.{alias}")
        for alias in chapter["graph"].imports:
            target = links.get(name + "." + alias)
            if target is None:
                require(alias not in expected, "PPL_PROOF_IMPORT", f"Missing proof supplier of {name}.{alias}")
                continue
            provider, key = target.split(".", 1)
            owner = chapters[provider]
            proof = owner["by"][key]
            if proof["role"] != "prove" and alias not in expected:
                continue
            item = expected.get(alias)
            spec = owner["requirements"]
            interface = spec.get("proof_exports", {}).get(key)
            require(item and proof["role"] == "prove" and interface and target == item["provider"]
                    and item["result"] == proof["result"],
                    "PPL_PROOF_IMPORT", f"Wrong proof supplier of {name}.{alias}")
            statement = next(x for x in owner["by"].values()
                             if x["role"] == "state" and x["result"] == proof["result"])
            source = owner["index"][2][item["result"]][0]
            digest = version(target, proof, statement, owner["index"][0][source], interface,
                             spec.get("proof_imports", {}), owner["by"])
            require(item["sha256"] == digest, "PPL_PROOF_VERSION", f"Recheck {name}.{alias} against {target}")
            for use, binding in item["uses"].items():
                event = chapter["by"][use]
                require(same_keys(binding["substitution"], interface["parameters"])
                        and same_keys(binding["hypotheses"], interface["hypotheses"]),
                        "PPL_HYPOTHESES", f"Instantiate every parameter and hypothesis of {target}", event)
                if event["role"] == "prove":
                    require(alias in results[event["result"]][1], "PPL_MATH",
                            f"Register {alias} among the proof dependencies of {event['result']}", event)
