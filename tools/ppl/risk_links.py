"""Bind named ETO occurrences to PPL events, independently of catalogue content."""
from collections import defaultdict

from core import require


CHALLENGE = {"risk", "fallacy", "interacts", "bias", "failure", "interaction"}
CONTROL = {"mitigates", "mitigation"}
REMAINDER = {"remains", "residual"}
OWNERS = {**dict.fromkeys(CHALLENGE, {"challenge"}),
          **dict.fromkeys(CONTROL, {"mitigate"}),
          **dict.fromkeys(REMAINDER, {"mitigate", "limit"}),
          "assessment": {"challenge", "mitigate", "limit"}}


def groups(refs):
    """Keep each explicit relation and its supporting codes on one teaching event.

    One ETO entry can carry both a control and a remaining risk. The latter
    can be taught separately, in a limit that depends on the control.
    """
    kinds = {a.partition(":")[0] for a in refs}
    assessment = "mitigates" if "mitigates" in kinds else "remains" if "remains" in kinds else "risk"
    for role, family in (("risk", CHALLENGE), ("mitigates", CONTROL), ("remains", REMAINDER)):
        if role in kinds or (role == "risk" and "fallacy" in kinds):
            yield {a for a in refs if a.partition(":")[0] in family
                   or (role == assessment and a.startswith("assessment:"))}


def check(steps, sites):
    """Use (document, name) as the key, since names are local to an outline."""
    bundles = {site: list(groups(refs)) for site, refs in sites.items()}
    if not any(bundles.values()):
        return

    owners, inherited = {}, {}
    for s in steps:
        key, role = s["id"], s["role"]
        # A revision may mention a former control without retaining its support.
        active = set()
        if role != "revise":
            for dep in s["needs"]:
                active.update(inherited.get(dep, ()))
        inherited[key] = active

        anchors = set(s.get("anchors", []))
        edges = defaultdict(set)
        for site in s["sources"]:
            for group in bundles.get(site, ()):
                if group.isdisjoint(anchors):
                    continue
                require(group <= anchors, "PPL_RISK_LINK",
                        f"Keep the anchors at {site} together. Missing {sorted(group - anchors)}", s)
                for anchor in group:
                    kind, _, name = anchor.partition(":")
                    if kind in {"risk", "mitigates", "remains", "interacts"}:
                        edges[kind].add((site.partition(".")[0], name))

        if role == "challenge":
            risks = edges["risk"]
            require(len(risks) <= 1, "PPL_RISK_LINK", "Separate distinct risk occurrences", s)
            for risk in risks:
                require(risk not in owners, "PPL_RISK_LINK", f"Repeated challenge for {risk[1]}", s)
                owners[risk] = key
            # A challenge cannot depend directly on another hypothesis.
            # Its earlier participant must be reached via that participant's control.
            require(edges["interacts"] <= active, "PPL_RISK_LINK",
                    "Require a control for each earlier interacting occurrence", s)
        elif role == "mitigate":
            targets = edges["mitigates"]
            expected = {risk for risk, owner in owners.items() if owner == s["challenge"]}
            require(expected == targets and s["challenge"] in s["needs"], "PPL_RISK_LINK",
                    "Bind mitigates to the named occurrence of this challenge", s)
            if targets and any(a.startswith("residual:") for a in anchors):
                require(edges["remains"] == targets, "PPL_RISK_LINK",
                        "Bind the residual to the same occurrence as the control", s)
            active.update(targets)
        if edges["remains"]:
            allowed = edges["mitigates"] if role == "mitigate" else active
            require(edges["remains"] <= allowed, "PPL_RISK_LINK",
                    "Trace remains to a control for the same occurrence", s)
