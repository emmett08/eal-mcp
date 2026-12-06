# Which delay did the scheduler use?

Trace T17 shows a retry scheduled for 1,500 seconds. The producer sent 1,500
and its schema specifies milliseconds. In a replay the client treats that
number as seconds. Changing only the unit reduces the delay to 1.5 seconds.

Did that defect cause T17? The scheduler could have selected a configured
delay instead. Even on the wire path a separate multiplier could have scaled
a correctly decoded duration by 1,000. All three mechanisms predict the same
delay. They predict different entries in the decision trace.

[case.eal](case.eal) asks three questions. Each stronger claim requires more
evidence.

| Claim | What would support it? |
| --- | --- |
| `diagnosis` | The incident used the builds under test, the upstream schema specifies milliseconds and the paired trial reproduces the delay. A configured override would challenge this candidate explanation. |
| `attribution` | The trace also records the scheduler selecting the wire value, the decoder reading 1,500 as seconds, a subsequent multiplier of one and a final wire value of 1,500,000 ms. |
| `repair` | Build c8 also reads the same input as milliseconds, schedules the right delay on replay and selects the configured 3,000 ms delay in a separate control, as c7 did. |

The six JSON files contain synthetic observations. The [manifest](tools.toml)
reads them locally. Each file carries the request the importer must match.
The schema predicate also checks the repository, revision, path and field
in the returned value. This exercise assumes the sources faithfully report
the incident and trials. It makes no network requests and runs no live scheduler.

## Reproduce premature closure

Run these commands in one shell from the repository root with matching
[installed applications](../../../docs/getting-started.md) and `jq` on
`PATH`. Stop if a command fails unexpectedly. Use a private copy for the
whole exercise. Inspect the source and the independent list of required
observations in [investigate.sh](investigate.sh) before saving the plan.
The fixed assessment time is one minute after the observations.

```sh
run=$(mktemp -d)
cp examples/executable/root-cause/* "$run/"
investigate() { sh "$run/investigate.sh" "$@"; }
investigate plan
investigate assess --evidence deployment --evidence specification --evidence replay
investigate review diagnosis
```

The assessment supports `diagnosis`. The objection is inactive because the
decision trace is missing. The review reports open coverage and identifies
`override` as unresolved. An agent can now request the trace for T17 on build
c7. If access fails, report the candidate explanation and the missing test.

## Follow the evidence to the repair

```sh
investigate assess --claim attribution
investigate review diagnosis
investigate assess --claim repair
investigate review repair
```

The first collection supplies the decision trace. The importer checks that
its request names T17 and c7. The measured Boolean is false, so `override`
fails its predicate and the objection remains inactive. Coverage for
`diagnosis` is now `covered`. The derived `wire_path` reads the same observation
through `bind` and checks the actual selection and conversion. This supports
`attribution`. Only the second collection supplies the two patch tests.

## Let the host check the proposed conclusion

```sh
investigate accept_repair
```

Report the repair claim only when this command succeeds and prints `true`.
The operator requires the six directly collected observations. The decision
also requires the derived `wire_path` predicate to hold. Coverage alone would
allow a measured result that contradicts the proposed explanation.

The script removes the current decision before each collection and gives
each attempt a fresh directory. After checking the assessment against the
collection, reviewed plan, empty context and fixed time, it publishes the
identity pair in `current.json`. Acceptance requests a fresh review of that
assessment and checks both IDs and the other identities again. If collection
fails, no previous result can supply the current decision. The `busy` directory
serialises the commands. Start a fresh copy if an interruption leaves it behind.

Keep the script, workspace and tool configuration under operator control.
The check applies to the most recent assessment made through this script.
After changing observations run `investigate assess` again. Checking a retained
assessment cannot detect a subsequent change to the underlying source.

## Give the rival explanations positive tests

First keep the wire path and final delay. Change how the client arrived at
that delay. In this fixture `decoder_unit` gives the unit assigned to the input,
`applied_scale` multiplies the resulting duration and `decoded_ms` records the
final wire value in milliseconds.

```sh
cp "$run/override.json" "$run/original"
jq '.value.decoder_unit = "ms" | .value.applied_scale = 1000' \
  "$run/original" > "$run/override.json"
investigate assess --claim repair
investigate review repair
if investigate accept_repair; then echo "Unexpected support"; else echo "Withhold the repair conclusion"; fi
```

The trial still reproduces a unit defect. The trace contradicts attribution
of T17 to that defect. Next examine where the multiplier came from.

Now test the configured delay.

```sh
jq '.value.used_override = true | .value.selected_source = "configured"' \
  "$run/original" > "$run/override.json"
investigate assess --claim repair
investigate review diagnosis
if investigate accept_repair; then echo "Unexpected support"; else echo "Withhold the repair conclusion"; fi
```

The rival claim now has support. The objection challenges the inference from
replay to incident. Coverage stays `covered` and `diagnosis` becomes `contested`.
Both patch tests can still pass. Trace the source of the configured value.

## Check whether another argument bypasses the path test

The operator requires a decision trace (`override`) for coverage. To attribute
T17 to the unit defect the operator also requires the positive result
`wire_path`. These are separate requirements. A trace showing extra scaling
provides the requested observation and contradicts the attribution.

After an assessment, `investigate advise` calls the text host operation
`suggest_revisions` (MCP tool `eal_suggest_revisions`) on `attribution`.
The helper supplies `necessary_conditions: [["wire_path"]]`. Run
`investigate advise '[]'` to omit that condition and inspect what the tool
can infer from the argument structure alone. Neither call changes the
assessment or grants permission to accept a repair.

To see why this distinction matters, run the following comparison from the
repository root. It creates private copies and prints the recommendation
for the scaling case.

```sh
sh examples/executable/root-cause/test-revisions.sh
```

One copy adds a second argument that cites the same rationale and omits the
path test.

```eal
argument shortcut = [premises diagnosis] via trace_selection => attribution
```

The third copy adds `evidence wire_path` to that second argument. The table
shows support for `attribution`.

| Decision record | Original | With shortcut | With path test restored |
| --- | --- | --- | --- |
| Decoder reads seconds | Supported | Supported | Supported |
| Decoder reads milliseconds and a multiplier supplies the delay | Unsupported | Supported | Unsupported |
| Record withheld from collection | Unsupported | Supported | Unsupported |

For the original source and confirming trace the tool returns no suggestions.
With the multiplier trace it recommends retaining the contrary evidence.
With the record withheld it identifies the missing observation and the
inactive objection that depends on it.

When the trace confirms the unit defect, the shortcut could still bypass
the check on a later incident. In the other two cases the retained result
already supports attribution despite a failed or unresolved condition.
Without the operator's condition the difference between routes raises a
question about intent. Here deleting the shortcut restores the intended
inference. The acceptance script separately checks `wire_path` and rejects
the repair in both adverse cases even with the shortcut.

A final control simulates another scheduler record. If either record can
independently establish the conversion, the operator can specify
`[["wire_path","audited_path"]]`. A route requiring the audit can then be
legitimate when the trace is unavailable. The operator still has to verify
that the alternative observation answers the same question.

## Apply the checks to another incident

Run `sh examples/executable/root-cause/test.sh` to exercise the operator
commands, including the revision comparison, failed collection after success,
recovery, mismatched IDs, a different conversion, a control using the wrong
branch and a different upstream revision.

For a real incident, replace p4, c7 and c8 with immutable revision or build
identities and connect each tool to a trusted source. Inspect the deployed
producer's schema and the consumer's branch selection. Record what each rival
predicts before collecting the distinguishing trace. Extend the argument and
the independent list of checks when inspection reveals another path. Choose
an assessment time and context appropriate to that decision. The review
cannot discover an omitted path on its own.
