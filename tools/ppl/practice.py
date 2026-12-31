"""Audit worked decisions and stage-specific risk reviews after PPL resolution."""
from core import phrases, require, same_keys

STAGE_ROLES = {"problem", "derive", "demonstrate", "revise", "transfer",
               "apply", "procedure", "evidence", "challenge"}
CATEGORIES = ("bias", "failure", "interaction")
APPLICATION = {"inputs", "proof", "result", "calculation", "decision", "check", "limit"}


def mechanisms(step):
    """A fallacy test is separate from hypotheses about an actor."""
    kinds = {a.partition(":")[0] for a in step.get("anchors", [])}
    selected = kinds & {*CATEGORIES, "fallacy"}
    if "interacts" in kinds:
        selected.add("interaction")
    if not selected and "risk" in kinds:
        selected.add("risk")  # Locally described, without a catalogue classification.
    return selected


def material(step):
    return step["role"] in STAGE_ROLES or any(a.startswith("stage:") for a in step.get("anchors", []))


def _application(step, record, by, proof_imports=()):
    require(same_keys(record, APPLICATION), "PPL_APPLICATION",
            "Supply premise mappings, proof, result, calculation, decision, check and limit", step)
    proof = record["proof"]
    require(isinstance(proof, str) and proof in step["needs"]
            and record["result"] == step["result"]
            and ((proof in by and by[proof]["role"] == "prove" and by[proof]["result"] == step["result"])
                 or (proof in proof_imports and proof == step["result"])),
            "PPL_APPLICATION_PROOF", "Name the actual proof used by the application", step)
    mappings = record["inputs"]
    require(same_keys(mappings, step["premises"]) and mappings
            and mappings.keys() <= set(step["needs"]) and all(map(phrases, mappings.values())),
            "PPL_INPUT_MAPPING", "Explain how every bound premise enters the model", step)
    for field in ("calculation", "decision", "check", "limit"):
        require(phrases(record[field]), "PPL_APPLICATION", f"Explain the {field}", step)


def _review(step, category, assessment, by, anchored):
    own = step["id"]
    fixed = category in anchored.get(own, ())
    if same_keys(assessment, {"excluded"}):
        require(not fixed and phrases(assessment["excluded"]), "PPL_EXCLUSION",
                f"Explain why {category} is inapplicable and retain all anchored mechanisms", step)
        return None
    require(same_keys(assessment, {"challenge", "mitigation", "why"}) and phrases(assessment["why"]),
            "PPL_ASSESSMENT", f"Link {category} to a challenge and control, or explain its exclusion", step)
    hazard = assessment["challenge"]
    require(isinstance(hazard, str) and hazard in anchored
            and (not fixed or hazard == own)
            and (not anchored[hazard] or category in anchored[hazard]),
            "PPL_MECHANISM", f"Unmatched {category} mechanism", step)
    control = assessment["mitigation"]
    require(isinstance(control, str) and control in by and by[control]["role"] == "mitigate"
            and by[control].get("challenge") == hazard and hazard in by[control]["needs"]
            and all(phrases(by[control].get(k)) for k in ("control", "justification", "cost", "residual")),
            "PPL_MITIGATION", f"Missing {category} control, warrant, cost or residual for {hazard}", step)
    return hazard, control


def check(steps, spec, *, proof_imports=()):
    """Check a single verified chapter against its separate practice review.

    The plan supplies provenance, typed premise bases and the actual challenge
    and control text. The review relates these to particular teaching events.
    No diagnostic here establishes that an intervention is effective.
    """
    require(same_keys(spec, {"applications", "stages"}), "PPL_PRACTICE",
            "Expected applications and stages")
    by = {s["id"]: s for s in steps}
    applications = {key for key, s in by.items() if s["role"] == "apply"}
    required = {key for key, s in by.items() if material(s)}
    require(isinstance(spec["applications"], dict), "PPL_APPLICATIONS", "Expected a map of applications")
    require(same_keys(spec["applications"], applications), "PPL_APPLICATIONS",
            f"Unmatched applications {sorted(applications ^ spec['applications'].keys())[:8]}")
    for key, record in spec["applications"].items():
        _application(by[key], record, by, proof_imports)
    stages = spec["stages"]
    require(isinstance(stages, dict), "PPL_STAGES", "Expected a map of stage reviews")
    require(required <= stages.keys() <= by.keys(), "PPL_STAGES",
            f"Missing stages {sorted(required - stages.keys())[:8]}, unknown {sorted(stages.keys() - by.keys())[:8]}")
    anchored = {key: mechanisms(s)
                for key, s in by.items() if s["role"] == "challenge"}
    linked, excluded, controls = 0, 0, set()
    for key, record in stages.items():
        step = by[key]
        categories = (*CATEGORIES, *sorted(anchored.get(key, set()).difference(CATEGORIES)))
        require(same_keys(record, categories), "PPL_CATEGORIES",
                f"Assess {', '.join(categories)} separately", step)
        hazards = set()
        for category in categories:
            pair = _review(step, category, record[category], by, anchored)
            if pair is None:
                excluded += 1
            else:
                hazard, control = pair
                hazards.add(hazard)
                controls.add(control)
                linked += 1
        require(key not in anchored or key in hazards, "PPL_MECHANISM",
                "A challenge must be assessed at its own stage", step)
    # History and withdrawn premises may explain a past treatment. A current
    # residual needs a live dependency on a reviewed control.
    controlled = set(controls)
    for key, step in by.items():
        if step["role"] != "revise" and not controlled.isdisjoint(step["needs"]):
            controlled.add(key)
        prefixes = {a.partition(":")[0] for a in step.get("anchors", [])}
        if "mitigation" in prefixes:
            require(key in controls, "PPL_MITIGATION", "No review cites this anchored mitigation", step)
        if "residual" in prefixes:
            require(key in controls or (step["role"] == "limit" and key in controlled),
                    "PPL_RESIDUAL", "Trace this limitation to a reviewed mitigation", step)
    return {"applications": len(applications), "stages": len(stages), "assessed": linked,
            "excluded": excluded, "controls": sorted(controls)}
