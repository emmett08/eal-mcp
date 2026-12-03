"""Render the registered disposition claims. EAL owns all lookup predicates."""

import json
import sys


def report(view):
    if (
        view["schema"] != "EAL/registered-claims/1"
        or view["claim"] != "disposition"
        or view["assessment_complete"] is not True
    ):
        raise ValueError("a completed registered disposition assessment is required")
    # Observation-id fanout may exceed the packet cap. These references are
    # unused here. Every claim, meaning and other qualification must survive.
    omissions = view["packet_omitted"]
    if view["packet_summary_complete"] is not (not omissions) or set(omissions) - {
        "claim_observations"
    }:
        raise ValueError("incomplete disposition claims; retrieve a larger packet")

    claims = view["premise_claims"]
    scope = claims["scope_known"]
    matched = [
        key.removeprefix("attempt_")
        for key, claim in claims.items()
        if key.startswith("attempt_") and claim["status"] == "supported"
    ]
    disposition = "insufficient"
    if (
        view["claim_result"]["status"] == "supported"
        and claims["journal_checked"]["status"] == "supported"
    ):
        close = claims["close_check"]["status"] == "supported"
        keep_open = claims["keep_open"]["status"] == "supported"
        if close == keep_open or close != bool(matched):
            raise ValueError("inconsistent registered disposition")
        disposition = "close" if close else "keep_open"
    return {
        "assessment_id": view["assessment_id"],
        "assessed_at": view["assessed_at"],
        "scope": json.loads(scope["statement"])
        if scope["status"] == "supported"
        else None,
        "disposition": disposition,
        "qualifying_attempts": matched if disposition != "insufficient" else None,
        "causal_scope": view["claim_result"]["statement"],
    }


if __name__ == "__main__":
    received = json.load(sys.stdin)
    print(json.dumps(report(received.get("result", received)), separators=(",", ":")))
