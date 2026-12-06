#!/bin/sh
# Run from a private copy of the example. Only this script advances current.json.
set -eu
CDPATH='' cd "$(dirname "$0")"
now=2026-11-15T09:01:00Z
# SHA-256 of the canonical context {}.
context=44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a
checks='["deployment","specification","replay","override"]'
repair_checks='["deployment","specification","replay","override","patch_replay","regression"]'

cli() { eal --workspace "$PWD" --registry "$PWD/tools.toml" "$@"; }

action=$1
shift
operation=review_discovery
conditions='[]'
# Serialise readers and writers. If invalidation fails, leave the lock in place.
mkdir busy
case "$action" in
  plan|assess) rm -f current.json ;;
esac
trap 'rm -f busy/request.json busy/response.json busy/review.json && rmdir busy' EXIT
trap 'exit 1' HUP INT TERM

case "$action" in
  plan)
    cli plan case.eal --claim repair > reviewed-plan.json
    cat reviewed-plan.json
    exit
    ;;
  assess)
    dir=$(mktemp -d attempt.XXXXXXXX)
    cli collect case.eal --context '{}' "$@" > "$dir/collection.json"
    collection=$(jq -ers --slurpfile plan reviewed-plan.json '
      select(length == 1) | .[0] |
      select(.context == {} and .source_digest == $plan[0].source_digest) |
      .collection_id | strings | select(length > 0)' "$dir/collection.json")
    cli reason case.eal --context '{}' --now "$now" --collection "$collection" > "$dir/result.json"
    jq -es --arg collection "$collection" --arg now "$now" --arg context "$context" \
      --slurpfile plan reviewed-plan.json '
      select(length == 1) | .[0] |
      select(.valid == true and (.assessment_id | strings | length > 0) and
        .collection_id == $collection and .assessed_at == $now and
        .context_fingerprint == $context and
        .source_digest == $plan[0].source_digest and
        .method_registry_fingerprint == $plan[0].method_registry_fingerprint) |
      {assessment_id, collection_id, assessed_at, context_fingerprint,
       source_digest, method_registry_fingerprint}' "$dir/result.json" > "$dir/identity.json"
    jq '.claims | map_values(.status)' "$dir/result.json"
    mv "$dir/identity.json" current.json
    exit
    ;;
  review) claim=$1 ;;
  advise)
    if [ "$#" -gt 1 ]; then echo 'Expected advise [necessary_conditions_json]' >&2; exit 2; fi
    claim=attribution
    operation=suggest_revisions
    conditions=${1:-'[["wire_path"]]'}
    ;;
  accept_repair) claim=repair ;;
  *) echo "Expected plan, assess, review, advise or accept_repair" >&2; exit 2 ;;
esac

if [ "$claim" = repair ]; then checks=$repair_checks; fi
# Check every exit status. A failed host must never leave usable output in a pipe.
jq -es --rawfile source case.eal --arg claim "$claim" --argjson required "$checks" \
  --arg operation "$operation" --argjson conditions "$conditions" '
  select(length == 1) | .[0] |
  {$operation, $source, assessment_id:.assessment_id, $claim, required_evidence:$required} +
    (if $conditions == [] then {} else {necessary_conditions:$conditions} end)
' current.json > busy/request.json
if ! eal-host --workspace "$PWD" --registry "$PWD/tools.toml" < busy/request.json > busy/response.json; then
  cat busy/response.json >&2
  exit 1
fi
jq -es --slurpfile id current.json --arg claim "$claim" --argjson required "$checks" \
  --arg operation "$operation" --argjson conditions "$conditions" '
  select(length == 1) | .[0] | select(.is_error == false) | .result |
  select(if $operation == "suggest_revisions" then
    .schema == "EAL/revision-advice/1" and .advisory_only == true and
    .necessary_conditions == ($conditions | map(unique) | unique)
  else .schema == "EAL/discovery-review/1" end) |
  select(.claim == $claim and
    .required_evidence == ($required | sort) and
    (.collection_id | strings | length > 0) and
    .collection_id == $id[0].collection_id and .assessment_id == $id[0].assessment_id and
    .assessed_at == $id[0].assessed_at and .context_fingerprint == $id[0].context_fingerprint and
    .source_digest == $id[0].source_digest and
    .method_registry_fingerprint == $id[0].method_registry_fingerprint)
' busy/response.json > busy/review.json

if [ "$action" != accept_repair ]; then
  cat busy/review.json
else
  jq -e '
    .assessment_complete == true and .evidence_coverage == "covered" and
    .undeclared_evidence == [] and .disconnected_evidence == [] and
    .unresolved_evidence == [] and .missing_provenance == [] and
    .inconclusive_reviews == [] and .unresolved_methods == [] and
    .claim_status == "supported" and .claims.attribution == "supported" and
    .assumptions.matching_builds.status == "supported" and
    .evidence.override.requirements == "not_met" and
    .evidence.wire_path.requirements == "met" and
    .evidence.patch_replay.requirements == "met" and
    .evidence.regression.requirements == "met"' busy/review.json
fi
