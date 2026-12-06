"""Render the registered disposition claims. EAL owns all lookup predicates."""

import json
import sys

import record_json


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

    result = view["claim_result"]
    claims = view["premise_claims"]
    scope = claims["scope_known"]
    matched = [
        key.removeprefix("attempt_")
        for key, claim in claims.items()
        if key.startswith("attempt_") and claim["status"] == "supported"
    ]
    disposition = "insufficient"
    if result["status"] == "supported":
        if scope["status"] != "supported" or claims["journal_checked"]["status"] != "supported":
            raise ValueError("supported disposition requires an admitted scope and journal")
        close = claims["close_check"]["status"] == "supported"
        keep_open = claims["keep_open"]["status"] == "supported"
        if close == keep_open or close != bool(matched):
            raise ValueError("inconsistent registered disposition")
        disposition = "close" if close else "keep_open"
    return {
        "assessment_id": view["assessment_id"],
        "assessed_at": view["assessed_at"],
        "claim_status": result["status"],
        "grounded_label": result["grounded_label"],
        "prose_verified": result["prose_verified"],
        "scope": record_json.loads(scope["statement"])
        if scope["status"] == "supported"
        else None,
        "disposition": disposition,
        "qualifying_attempts": matched if disposition != "insufficient" else None,
        # This limit applies even when the journal cannot settle the disposition.
        "causal_scope": "These request and reply records alone cannot establish a cause of recovery.",
    }


if __name__ == "__main__":
    try:
        received = record_json.loads(sys.stdin.read())
        output = report(received.get("result", received))
    except ValueError as error:
        sys.exit(str(error))
    print(json.dumps(output, separators=(",", ":")))
