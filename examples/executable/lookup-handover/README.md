# Replay a scoped lookup handover

A service owner recorded the intended route, trace, lookup mode, change time and deadline in `policy.json`. A separate recorder supplied paired requests and replies in `journal.json`. The example determines whether the original lookup succeeded after the change. The records supply no causal intervention or comparison.

Run from the repository root with the built EAL binaries on `PATH` and Python 3. The assessment time below replays the bundled observations one minute after their original timestamp. Both external observations and their derivations have a one-day freshness limit.

```sh
example="$PWD/examples/executable/lookup-handover"
run=$(mktemp -d)
run=$(cd -P "$run" && pwd)
cp "$example"/{policy.json,journal.json,tools.toml} "$run/"
python3 "$example/prepare.py" --policy "$run/policy.json" \
  --journal "$run/journal.json" --output "$run/case.eal"
eal --workspace "$run" --registry "$run/tools.toml" register case.eal \
  --entry-id lookup --claim disposition --context '{}'
eal --workspace "$run" --registry "$run/tools.toml" assess-known lookup \
  --claim disposition --now 2026-11-15T09:01:00Z > "$run/assessment.json"
id=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["assessment_id"])' "$run/assessment.json")
printf '{"operation":"get_known_packet","entry_id":"lookup","claim":"disposition","assessment_id":"%s","view":"claims","packet_limits":{"max_bytes":65536,"max_statement_bytes":4096}}\n' "$id" |
  eal-host --workspace "$run" --registry "$run/tools.toml" --exposure registered --known-entry lookup |
  python3 "$example/report.py"
```

The registered report names `A2` as the qualifying attempt and returns `close`. Its all-mode lookup on the required route returned the required trace at exactly the cutoff. `A1` used blocks-only mode.

## Evidence and interpretation

The package preparer reads the scope and row IDs to emit bindings for a finite journal of zero to eight attempts. It checks the scope, coverage endpoint and paired attempt fields. Native `json_file` bindings independently acquire both timestamped observations. EAL compares the acquired scope to the declared scope, checks the dossier ID and checks the row count, each ID and each request/reply pairing. Keep the input files immutable during preparation and assessment. For another recording, prepare a new case with its original timestamps and select the intended assessment time.

The owner and recorder express payload times as integer seconds from the
same origin. The preparer and the EAL argument require integers for the
change, cutoff, coverage, request and reply times. A journal ending at
1794733199.999999999 seconds falls one nanosecond short of a cutoff at
1794733200 seconds. Conversion to binary floating point can erase that gap. EAL checks `equal(t % 1, 0)` because a floating
remainder of 0.0 differs in type from integer zero. The preparer also
rejects repeated JSON names, even when one occurrence uses a Unicode escape.
Native acquisition checks the files independently.

If observations need finer resolution, choose a common finer unit for
all five times, adapt the declarations and convert from the original
measurements before rounding. A collector must establish the precision
of the source. An integer field alone cannot show how the recorder
obtained it.

An attempt qualifies when its request mode, route and trace match the scope, its issue time is strictly after the change, and its own HTTP 200 reply returns that trace between issue and the inclusive cutoff. EAL requires complete declared coverage through the cutoff and admissible records for every listed pair before it returns a disposition and the full list of qualifying attempts. The recorder supplies the coverage assertion. The program cannot detect an unrecorded request that the recorder claims to have covered.

Binding copies values. An attempt can justify closure only if the row,
the comparison and the selected scope all pass their own checks.
The argument for keeping the check open likewise requires admission
of every comparison before using the copied flags.

A positive witness supports `close_check`. A separately evaluated negative result over the whole journal supports `keep_open`. An unresolved disposition in a successfully returned assessment produces `insufficient` and a null qualifying list. A failed acquisition or packet operation can instead return an error without a report. For example, a mismatched dossier, mismatched reply ID, inverted request/reply times, stale or insufficient coverage, or unreadable evidence prevents a resolved result. The preparer rejects missing or incorrectly typed scope and attempt fields and bounds the rendered scope at 4,096 bytes. Native checks require the dossier and cutoff coverage. An expressly recorded null returned trace is admissible and cannot qualify.

The report retains the disposition claim's status, grounded label and
`prose_verified` flag. The example uses authored prose. A supported claim
still needs a reviewer to check how its wording corresponds to the rule.
The separate limit on causal attribution applies even when the journal
leaves the disposition unresolved. The report copies a known scope only
after EAL has checked it against the acquired policy. It permits omissions
limited to observation references.

The reporter rejects duplicate names in the packet and its embedded scope.

For further detail, request a packet using the same entry, claim and
assessment identifiers. The host needs to expose the entry, retain the
assessment and match its source, context and method registry.
[Registered retrieval](../../../docs/packets.md) preserves the original
assessment time. Size and traversal limits still apply. Raw observations
can require separate operator access.

Run `python3 examples/executable/lookup-handover/test_report.py` from the
repository root to check the reports, including a mismatched reply, repeated
names and a journal ending a fraction of a second early. The tests also
change the files after preparation to exercise native admission separately.
For the measured reports and their original token counts, see the [archived comparison](../../../experiments/registered-packet-delivery/).
