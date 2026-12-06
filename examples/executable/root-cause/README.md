# Which delay did the scheduler use?

Trace T17 shows a retry scheduled for 1,500 seconds. The producer sent 1,500
and its schema specifies milliseconds. In a replay the client treats that
number as seconds. Changing only the unit reduces the delay to 1.5 seconds.

The replay exposes a defect. Did that defect cause T17? The scheduler can
override the decoded delay with a configured value. Both paths could produce
the observed delay. The decision trace distinguishes them.

[case.eal](case.eal) asks three questions. Each stronger claim requires more
evidence.

| Claim | What would support it? |
| --- | --- |
| `diagnosis` | The incident used the builds under test, the upstream schema specifies milliseconds and the paired trial reproduces the delay. A configured override would defeat the inference to T17. |
| `attribution` | The decision trace also identifies the wire path, records the matching decoded delay and rules out the override. |
| `repair` | Build c8 also schedules the right delay on replay and preserves the 3,000 ms configured delay in a separate control. |

The six JSON files contain synthetic observations. The [manifest](tools.toml) reads
them locally. The example shows what the server can check. It makes
no network requests and runs no live scheduler.

## Reproduce premature closure

Run these commands in one shell from the repository root with the
[installed applications](../../../docs/getting-started.md) and `jq` on
`PATH`. Use a temporary copy so that the last experiment can change its inputs.
The fixed assessment time is one minute after the observations.

```sh
run=$(mktemp -d)
cp examples/executable/root-cause/* "$run/"
case_cli() {
  eal --workspace "$run" --registry "$run/tools.toml" "$@"
}
assess() {
  case_cli collect case.eal --context '{}' "$@" > "$run/collection.json" &&
  case_cli reason case.eal --context '{}' --now 2026-11-15T09:01:00Z \
    --collection "$(jq -er .collection_id "$run/collection.json")" > "$run/result.json" &&
  jq '.claims | map_values(.status)' "$run/result.json"
}
full_review() {
  jq -n --rawfile source "$run/case.eal" \
    --arg assessment_id "$(jq -er .assessment_id "$run/result.json")" \
    --arg claim "$1" --argjson required_evidence "$2" \
    '{operation:"review_discovery", $source, $assessment_id, $claim, $required_evidence}' |
    eal-host --workspace "$run" --registry "$run/tools.toml" |
    jq -e 'if .is_error then error(.error) else .result end'
}
review() {
  full_review "$@" | jq -e '
      {claim, claim_status, evidence_coverage, unresolved_evidence,
       override: .evidence.override.requirements, objections}'
}

# Fix the expected checks independently of the plan under review.
checks='["deployment","specification","replay","override"]'
repair_checks='["deployment","specification","replay","override","wire_path","patch_replay","regression"]'
# Keep this plan after inspecting the source and before delegating collection.
case_cli plan case.eal --claim repair > "$run/reviewed-plan.json"
case_cli plan case.eal --claim diagnosis
assess --evidence deployment --evidence specification --evidence replay
review diagnosis "$checks"
```

The assessment supports `diagnosis`. The objection is inactive because the
decision trace is missing. The review reports open coverage and identifies
`override` as unresolved. An agent can now request the trace for T17 on build
c7. If access fails, report the candidate explanation and the missing test.

## Follow the evidence to the repair

```sh
assess --claim attribution
review diagnosis "$checks"
assess --claim repair
review repair "$repair_checks"
```

The first collection supplies the decision trace. The importer checks that
its request names T17 and c7. The measured Boolean is false, so `override`
fails its predicate and the objection remains inactive. Coverage for
`diagnosis` is now `covered`. The derived `wire_path` reads the same observation
through `bind` and checks the actual selection. This supports `attribution`.
Only the second collection supplies the two patch tests.

## Let the host check the proposed conclusion

For this fixed historical case the host can require the reviewed programme,
the intended claim and the expected results. Run the check directly against
the server. Keep the plan, assessment identity, context and tool configuration
under host control. In production also check the intended context fingerprint
and choose an assessment time appropriate to the decision.

```sh
accept_repair() {
  full_review repair "$repair_checks" |
    jq -e --slurpfile plan "$run/reviewed-plan.json" \
      --arg id "$(jq -er .assessment_id "$run/result.json")" '
      .schema == "EAL/discovery-review/1" and
      .assessment_id == $id and .assessed_at == "2026-11-15T09:01:00Z" and
      .source_digest == $plan[0].source_digest and
      .method_registry_fingerprint == $plan[0].method_registry_fingerprint and
      .claim == "repair" and .assessment_complete == true and
      .evidence_coverage == "covered" and .claim_status == "supported" and
      .claims.attribution == "supported" and
      .assumptions.matching_builds.status == "supported" and
      .evidence.override.requirements == "not_met" and
      .evidence.wire_path.requirements == "met" and
      .evidence.patch_replay.requirements == "met" and
      .evidence.regression.requirements == "met"'
}
accept_repair
```

Only a successful check supports reporting the narrow repair claim. On failure
the host can return the gaps to the agent or report what remains unresolved.
The rule is specific to this case. Other arguments can require different
observations and different directions of effect.

## Give the rival explanation a positive test

```sh
jq '.value.used_override = true | .value.selected_source = "configured"' \
  "$run/override.json" > "$run/changed.json"
mv "$run/changed.json" "$run/override.json"
assess --claim repair
review diagnosis "$checks"
if accept_repair; then echo "Unexpected support"; else echo "Withhold the repair conclusion"; fi
```

The rival claim now has support. The objection challenges the inference from
replay to incident. Coverage stays `covered` and `diagnosis` becomes `contested`.
The patch can still pass both tests. An engineer investigating this variant
would next trace the source of the configured value.

For a real incident, replace p4, c7 and c8 with immutable revision or build
identities and connect each tool to a trusted source. Inspect the deployed
producer's schema and the consumer's branch selection. Record what each rival
predicts before collecting the distinguishing trace. Extend the argument and
the independent list of checks when inspection reveals another path. The
review cannot discover an omitted path on its own.
