#!/bin/sh
# Exercise the documented operator commands against the installed applications.
set -eu
CDPATH='' cd "$(dirname "$0")"
sh test-revisions.sh
run=$(mktemp -d)
trap 'rm -rf "$run"' EXIT
cp case.eal tools.toml deployment.json specification.json replay.json override.json \
  patch_replay.json regression.json investigate.sh "$run/"
cd "$run"
case_cli() { sh investigate.sh "$@"; }
reject() {
  if "$@" > log 2>&1; then
    echo "Unexpected success: $*" >&2
    cat log >&2
    exit 1
  fi
}
change() {
  jq "$2" "$1" > changed.json
  mv changed.json "$1"
}
missing_trace() {
  mv override.json saved
  reject case_cli assess --claim repair
  test ! -e current.json
  reject case_cli accept_repair
  mv saved override.json
}

case_cli plan > /dev/null
missing_trace
case_cli assess --evidence deployment --evidence specification --evidence replay > /dev/null
case_cli review diagnosis > review.json
jq -e '.claim_status == "supported" and .evidence_coverage == "open" and
  .unresolved_evidence == ["override"]' review.json
reject case_cli accept_repair

case_cli assess --claim repair > /dev/null
case_cli accept_repair
cp current.json previous.json
missing_trace
case_cli assess --claim repair > /dev/null
case_cli accept_repair
# Both assessments support the claim. Neither cross-pair is a valid review.
cp current.json latest.json
for key in collection_id assessment_id; do
  jq --slurpfile old previous.json --arg key "$key" '.[$key] = $old[0][$key]' latest.json > current.json
  reject case_cli accept_repair
  reject case_cli advise
done
cp latest.json current.json
case_cli accept_repair

# Even plausible JSON from a failing process cannot authorise acceptance.
mkdir fail
real_cli=$(command -v eal)
real_host=$(command -v eal-host)
export real_cli real_host
cat > fail/eal <<'EOF'
#!/bin/sh
"$real_cli" "$@" || exit 1
case " $* " in *" reason "*) exit 1 ;; esac
EOF
cat > fail/eal-host <<'EOF'
#!/bin/sh
"$real_host" "$@"
exit 1
EOF
chmod +x fail/eal fail/eal-host
(
  PATH="$PWD/fail:$PATH"
  reject case_cli accept_repair
  reject case_cli advise
  reject case_cli assess --claim repair
  test ! -e current.json
)
reject case_cli accept_repair
case_cli assess --claim repair > /dev/null
case_cli accept_repair

# The final duration stays fixed. Each individual mismatch must matter.
cp override.json original
for edit in '.value.decoder_input = 1' '.value.decoder_unit = "ms"' \
  '.value.applied_scale = 1000' '.value |= (.decoder_unit = "ms" | .applied_scale = 1000)'; do
  cp original override.json
  change override.json "$edit"
  case_cli assess --claim repair > /dev/null
  case_cli review repair > review.json
  jq -e '.evidence.wire_path.requirements == "not_met" and
    .claims.attribution != "supported" and .claim_status != "supported"' review.json
  reject case_cli accept_repair
done
cp original override.json
# A coincidentally correct duration on the wrong branch fails the control.
cp regression.json control
change regression.json '.value.candidate_source = "wire"'
case_cli assess --claim repair > /dev/null
case_cli review repair > review.json
jq -e '.claims.attribution == "supported" and .evidence.regression.requirements == "not_met" and
  .claim_status != "supported"' review.json
reject case_cli accept_repair
cp control regression.json

change specification.json '.value.revision = "other"'
case_cli assess --claim repair > /dev/null
case_cli review repair > review.json
jq -e '.evidence.specification.requirements == "not_met" and .claim_status != "supported"' review.json
reject case_cli accept_repair
echo 'Root cause discovery checks passed'
