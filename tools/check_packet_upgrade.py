"""Retrieve old registered assessments through the current host without reacquisition."""
import argparse
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory


SOURCE = """language "EAL/4"
environment lab {
  require site == "bench"
}
tool reader {
  version "1"
}
evidence sample {
  tool reader
  kind sample
  environment lab
  max_age 60
  require trials == 100
}
reasoning check {
  method "inductive/1"
  rationale "Compare the lower limit with the registered threshold."
  REQUIREMENTS
}
claim works {
  statement "The lower limit satisfies the registered comparisons."
  environment lab
  proposition {
    subject "sample"
    quantity "probability"
    unit "1"
    scope "bench"
    valid_from "2039-01-01T00:00:00Z"
    valid_until "2041-01-01T00:00:00Z"
    query {"confidence":0.95}
    result lower >= 0
  }
}
argument route = [evidence sample] via check => works binding sample
"""


def expect(actual, expected, field):
    if actual != expected:
        raise ValueError(f"{field}: expected {expected!r}, got {actual!r}")


def run(root, binary, *args, request=None):
    env = dict(os.environ, PATH=str(binary.parent) + os.pathsep + os.environ["PATH"])
    result = subprocess.run(
        [binary, "--workspace", root, "--registry", root / "tools.toml", *args],
        cwd=root, env=env, input=json.dumps(request) if request else None,
        stdout=subprocess.PIPE, text=True, timeout=60,
    )
    if result.returncode:
        raise ValueError(result.stdout)
    return json.loads(result.stdout)


def verify(old, current, conditions, full_outcomes, omitted):
    expect(len(full_outcomes), len(conditions), "expected comparisons")
    outcomes = full_outcomes[:len(full_outcomes) - omitted]
    with TemporaryDirectory() as folder:
        root = Path(folder).resolve()
        context = {"site": "bench"}
        source = SOURCE.replace("REQUIREMENTS", "\n  ".join("require " + c for c in conditions))
        (root / "case.eal").write_text(source)
        (root / "tools.toml").write_text(
            '[tools.reader]\nkind="json_file"\nversion="1"\npath="observation.json"\n')
        observation = root / "observation.json"
        observation.write_text(json.dumps({
            "observed_at": "2040-01-01T00:00:00Z", "context": context,
            "request": {"tool": "reader", "tool_version": "1", "input": {}, "context": context},
            "value": {"successes": 2, "trials": 100},
        }))
        run(root, old / "eal", "register", "case.eal", "--entry-id", "demo",
            "--claim", "works", "--context", json.dumps(context))
        saved = run(root, old / "eal", "assess-known", "demo", "--claim", "works",
                    "--now", "2040-01-01T00:00:01Z")
        original = saved["packet"]
        expect(original["schema"], "EAL/assessment-packet/2", "writer")
        expect(original["arguments"]["route"]["method_result"]["require_holds"],
               [s == "met" for s in outcomes], "old projection")
        observation.unlink()
        response = run(root, current / "eal-host", "--exposure", "registered",
                       "--known-entry", "demo", request={
                           "operation": "get_known_packet", "entry_id": "demo",
                           "claim": "works", "assessment_id": saved["assessment_id"],
                       })
        if response["is_error"]:
            raise ValueError(response["content"])
        result = response["result"]
        for key in ("assessment_id", "assessed_at", "source_digest", "context_fingerprint",
                    "method_registry_fingerprint", "status"):
            expect(result[key], saved[key] if key in saved else original[key], key)
        packet = result["packet"]
        expect(packet["schema"], "EAL/assessment-packet/4", "reader")
        expect(packet["collection_id"], original["collection_id"], "collection")
        method = packet["arguments"]["route"]["method_result"]
        expect(method["require_results"], outcomes, "recovered comparisons")
        expect(method.get("require_omitted", 0), omitted, "local omissions")
        expect(packet["omitted"].get("method_requirements", 0), omitted, "packet omissions")
        expect(packet["summary_complete"], omitted == 0, "summary completeness")
        print(f"Recovered {outcomes[0]} from the same assessment, {omitted} omitted")

        # Operator advice uses the full retained result, even when the packet
        # above omits the decisive comparison. The observation is still absent.
        reply = run(root, current / "eal-host", request={
            "operation": "suggest_revisions", "source": source, "claim": "works",
            "assessment_id": saved["assessment_id"], "required_evidence": ["sample"],
        })
        expect(reply["is_error"], False, "historical revision advice")
        advice = reply["result"]
        for key in ("assessment_id", "assessed_at", "source_digest", "context_fingerprint",
                    "method_registry_fingerprint"):
            expect(advice[key], result[key], "advice " + key)
        expect(advice["collection_id"], original["collection_id"], "advice collection")
        expect(advice["suggestions_complete"], True, "advice completeness")
        expected = {
            "retain_method_result": ("not_met", "first_failed_index"),
            "resolve_method": ("unresolved", "first_unresolved_index"),
        }
        for rule, (outcome, index) in expected.items():
            actual = [s["observed"][index] for s in advice["suggestions"]
                      if s["rule"] == rule and s["target"]["id"] == "route"]
            expect(actual, [full_outcomes.index(outcome)] if outcome in full_outcomes else [], rule)
        print("Verified revision advice against the full retained comparisons")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old_bin", type=Path)
    parser.add_argument("current_bin", type=Path)
    args = parser.parse_args()
    bins = args.old_bin.resolve(), args.current_bin.resolve()
    verify(*bins, ["lower > 0.8"], ["not_met"], 0)
    verify(*bins, ["lower / (lower - lower) > 0.8"], ["unresolved"], 0)
    verify(*bins, [f"lower < {i}" for i in range(1, 17)] + ["lower > 0.8"],
           ["met"] * 16 + ["not_met"], 1)
