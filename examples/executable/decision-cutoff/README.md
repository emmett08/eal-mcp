# Which reading could the duty engineer use at 10:00?

The instrument took reading R1 at 09:59 UTC on 1 January 2020. Its
calibration covered 09:55 through 09:59 inclusive. At 10:05 a reviewer
obtained a delivery log showing receipt by the duty engineer at 10:00.
The team accepts delivery at the decision cutoff. This example tests
calibration and delivery. A decision to act needs its own justification.

The three synthetic records assume unique reading and clock identifiers.
Their payload times count whole minutes from 09:00 on the same UTC reference.
The instrument timestamp matches the payload measurement time. A real
collector must establish these correspondences and the authority of the
certificate and delivery log. The review time can be later than delivery.

The sources and the comparisons require JSON integers for the measurement,
both calibration endpoints and the receipt. In EAL, `equal(t % 1, 0)`
distinguishes an integer remainder from floating 0.0. This rejects a receipt
at 60.000000000000001 minutes even if a binary64 reader rounds it to 60.0.
An exact receipt at minute 60 meets the deadline. For a finer clock, the
collector would need to preserve the original precision and express the
four times and the cutoff in a common finer unit.

With the native EAL binaries on `PATH`, run the cases from the repository root.

```sh
python3 examples/executable/decision-cutoff/test_cutoff.py
```

| Change to the supplied observations | Calibration covers the reading | Evidence of receipt by the duty engineer by 10:00 |
|---|---|---|
| None | Yes | Yes |
| Receipt at 10:01 | Yes | No |
| Another recipient at 10:00 | Yes | No |
| Reading taken at 10:00 | No | Yes |

At the 10:05 assessment all four readings meet the one-hour age limit.
In the third case, the time comparison still succeeds. The argument
also cites the delivery record because the recipient check belongs to
that declaration. Binding its time into the calculation alone would
leave the recipient unchecked in the argument.

The tests also vary the precision of each field and repeat the receipt
key in both orders. Native acquisition rejects duplicate decoded names.
An unusable receipt leaves independent calibration evidence intact.
An unusable certificate likewise leaves evidence of delivery intact.
A failure to identify the measurement time affects both conclusions.

The tests reuse each collection at 11:01. The reading now exceeds the
allowed age. Reassessment changes the support available under that age
rule. The original delivery time stays fixed. Importing the logs today
establishes neither when the engineer received R1 nor whether the
engineer used it.
