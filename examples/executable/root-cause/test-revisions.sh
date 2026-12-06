#!/bin/sh
# Compare three sources on the same observations. All edits stay in private copies.
set -eu
CDPATH='' cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
run() { sh "$work/investigate.sh" "$@"; }
cp tools.toml deployment.json specification.json replay.json patch_replay.json \
  regression.json investigate.sh "$work/"

route_filter='def bypass: .rule == "required_condition_bypassed" or .rule == "possible_condition_bypass";'
printf '%s\t%s\t%s\t%s\n' source trace attribution bypass_rule
for source in original shortcut guarded; do
  cp case.eal "$work/case.eal"
  case "$source" in
    shortcut) extra='' ;;
    guarded) extra=', evidence wire_path' ;;
  esac
  if [ "$source" != original ]; then
    echo "argument shortcut = [premises diagnosis$extra] via trace_selection => attribution" >> "$work/case.eal"
  fi
  run plan > /dev/null
  for trace in observed scaled withheld; do
    cp override.json "$work/override.json"
    coverage=covered
    expected=unsupported
    case "$trace" in
      observed) predicate=met; expected=supported ;;
      scaled)
        predicate=not_met
        jq '.value.decoder_unit="ms" | .value.applied_scale=1000' override.json > "$work/override.json"
        ;;
      withheld) predicate=unresolved; coverage=open ;;
    esac
    if [ "$trace" = withheld ]; then
      run assess --evidence deployment --evidence specification --evidence replay \
        --evidence patch_replay --evidence regression > "$work/result"
    else
      run assess --claim repair > "$work/result"
    fi
    rule=none
    if [ "$source" = shortcut ]; then
      expected=supported
      if [ "$trace" = observed ]; then rule=possible_condition_bypass
      else rule=required_condition_bypassed
      fi
    fi
    jq -e --arg status "$expected" '.diagnosis == "supported" and .attribution == $status and
      .repair == $status' "$work/result" > /dev/null
    run review attribution > "$work/review"
    jq -e --arg coverage "$coverage" --arg predicate "$predicate" '
      .assessment_complete and .evidence_coverage == $coverage and
      .evidence.wire_path.requirements == $predicate' "$work/review" > /dev/null

    # Compare the echoed identity and make sure advice cannot change the active decision.
    cp "$work/current.json" "$work/before"
    run advise > "$work/advice"
    jq -e --arg rule "$rule" --arg predicate "$predicate" "$route_filter"'
      .suggestions_complete and .condition_results.wire_path == $predicate and
      all(.suggestions[] | select(bypass);
        .basis == (if $predicate == "met" then "structural" else "observed" end) and
        (.observed.witness_arguments | index("shortcut")) != null and
        .observed.alternatives == [{id:"wire_path", requirements:$predicate}]) and
      ([.suggestions[] | select(bypass) | [.rule,.target.kind,.target.id]] ==
        (if $rule == "none" then [] else [[$rule,"argument","shortcut"]] end))
    ' "$work/advice" > /dev/null
    if [ "$source" = original ]; then
      # A measured negative about the rival is expected on the wire path.
      # For the two adverse records, preserve the distinction between a
      # contradictory observation and a trace we still need to collect.
      jq -e --arg trace "$trace" '
        if $trace == "observed" then .suggestions == []
        elif $trace == "scaled" then
          any(.suggestions[]; .rule == "retain_negative_evidence" and .target.id == "wire_path")
        else
          any(.suggestions[]; .rule == "resolve_evidence" and .target.id == "override") and
          any(.suggestions[]; .rule == "inactive_objection_gap" and .target.id == "bypass")
        end
      ' "$work/advice" > /dev/null
    fi
    # Without a stated necessity the asymmetry warrants a question.
    run advise '[]' > "$work/unprompted"
    jq -e --arg source "$source" "$route_filter"'
      .suggestions_complete and all(.suggestions[]; bypass | not) and
      (any(.suggestions[]; .rule == "compare_support_routes" and .basis == "question" and
        .target.id == "shortcut" and .observed.omitted_inputs == ["wire_path"]) ==
        ($source == "shortcut"))
    ' "$work/unprompted" > /dev/null
    cmp "$work/before" "$work/current.json"
    if [ "$trace" = observed ]; then
      run accept_repair > "$work/decision"
      test "$(cat "$work/decision")" = true
    else
      if run accept_repair > "$work/decision"; then exit 1; fi
      test "$(cat "$work/decision")" = false
    fi
    printf '%s\t%s\t%s\t%s\n' "$source" "$trace" "$expected" "$rule"
    if [ "$source/$trace" = shortcut/scaled ]; then
      jq '.suggestions[] | select(.rule == "required_condition_bypassed")' "$work/advice"
    fi
  done
done

# A separate scheduler audit can establish the conversion when the ordinary
# trace is unavailable. The author explicitly permits either source.
cp case.eal "$work/case.eal"
cat >> "$work/case.eal" <<'EAL'
tool audit_log {
  version "1"
}
context environment incident, max_age 3600, kind observation {
  evidence audited_path {
    tool audit_log
    input {"trace":"T17","client":"c7"}
    require selected_source == "wire"
    require decoder_input == 1500
    require decoder_unit == "s"
    require applied_scale == 1
    require decoded_ms == 1500000
  }
  argument audited = [premises diagnosis, evidence audited_path] via trace_selection => attribution
}
EAL
cat >> "$work/tools.toml" <<'TOML'
[tools.audit_log]
kind = "json_file"
version = "1"
path = "audit.json"
TOML
jq '.request.tool = "audit_log"' override.json > "$work/audit.json"
run plan > /dev/null
run assess --evidence deployment --evidence specification --evidence replay \
  --evidence audited_path > "$work/result"
jq -e '.attribution == "supported"' "$work/result" > /dev/null
run advise > "$work/strict"
jq -e 'any(.suggestions[]; .rule == "required_condition_bypassed" and
  .target.id == "audited")' "$work/strict" > /dev/null
run advise '[["wire_path","audited_path"]]' > "$work/either"
jq -e "$route_filter"'
  .suggestions_complete and .condition_results == {audited_path:"met",wire_path:"unresolved"} and
  .evidence_coverage == "open" and all(.suggestions[]; bypass | not)
' "$work/either" > /dev/null
echo 'Alternative source check passed'
