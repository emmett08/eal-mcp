# Applying a result from an earlier chapter

An engineering claim can depend on a particular proof. A reader might also
benefit from a reminder of an earlier explanation. Treat these relationships
separately. Keep `builds:` for the earlier teaching step. Use the existing
PPL `supply` and `needs` syntax with the following optional chapter contract
fields for a proof dependency.

## Provide the result

Suppose chapter `Bounds` proves `upper` at event `bound`. Its assumption
`atMost` gives x ≤ 3. Multiplying by two establishes 2x ≤ 6. In the chapter
requirements, add this member.

```json
{
  "proof_exports": {
    "bound": {
      "parameters": [
        "x"
      ],
      "hypotheses": [
        "atMost"
      ]
    }
  }
}
```

List all direct assumption events required by either the statement or the
proof. Expose any material restriction implicit in the prose as a named
assumption before exporting the result. The checker can verify completeness
against declared events only. Semantic review must examine the restrictions
in the mathematics.

## Instantiate it

In `Decision`, declare `limit` in the ordinary chapter imports. The manuscript
binds that alias with `supply Decision.limit from Bounds.bound;` and the same
supplier in the manuscript requirements. In the receiving chapter, add the
following member, replacing the digest placeholder with the reviewed value.

```json
{
  "proof_imports": {
    "limit": {
      "provider": "Bounds.bound",
      "result": "upper",
      "sha256": "<64 lowercase hex digits>",
      "uses": {
        "load": {
          "substitution": {
            "x": "Maximum mass per container in kg."
          },
          "hypotheses": {
            "atMost": {
              "step": "mass",
              "reason": "Each container weighs at most 3 kg."
            }
          },
          "warrant": "eto:decision.W1"
        }
      }
    }
  }
}
```

For an application, use `result "limit"`, include `limit` and `mass` in
`needs`, and include the local warrant in `sources`. Give `mass` its
ordinary typed premise basis. The practice review names `limit` in both
`proof` and `result`. With a stipulated mass bound, the application's status
remains conditional. This route reuses the original result without copying
its statement or proof to the receiver.

For a specialisation, give the new local theorem its own statement and
proof. List the alias in its mathematical record's `requires` and in the
proof event's `needs`, even if its statement already requires the alias.
Record the use under the local proof ID. Each
hypothesis maps to a required local step. General proofs still exclude
local case evidence. For either use, the ETO warrant must occur among
the consumer's sources. Ordinary EJL checks still apply to that ETO site.

## Review and changes

Use `proof_links.version(provider, proof, statement, result, interface,
imports, events)` after reviewing the supplier. Pass the qualified event
name, parsed proof and statement events, mathematical record returned by
`sources.documents`, the export declaration, the supplying chapter's
`proof_imports` (or an empty object) and its events by ID. The function
uses the PPL canonical fingerprint on the qualified name, both teaching
texts, mathematical record, parameter and hypothesis lists, named
hypothesis texts and upstream import records. Review downstream uses before
updating their version keys. The ordinary source pins and route checks
remain in force for other inputs.

When any chapter opts in, a manuscript checks all its cross-chapter proof
supplies against the typed records. Entry skills remain assumptions about
readers. They cannot satisfy a typed proof import. Existing manuscripts
without these fields retain their earlier behaviour. Checking a chapter
alone leaves its provider resolution outstanding. The full manuscript
check verifies identity, version, order, active status, complete parameter
and hypothesis mappings, and application provenance. It cannot establish
that a substitution preserves meaning or that an empirical premise holds.

## Reviewed instantiations

An imported result can supply a conditional proof, or a claim about a
particular case. Identify the receiving chapter's own `W` site in
`warrant`. The site must appear on the event. A definition, a different
chapter's warrant or a claim identifier cannot substitute for that site.

Each mathematical use in `PPL-development/2` adds `review` alongside
`substitution`, `hypotheses` and `warrant`. A supported case application
of an imported theorem requires it in either format. Suppose the
receiving plan is called `decision`. The stipulated mass example would
carry the following review.

```json
{
  "kind": "application",
  "scope": "pair",
  "consumer": "decision.load",
  "result": "limit",
  "domains": {"x": "Nonnegative container masses in kilograms."},
  "standing": {"atMost": "conditional"},
  "challenge": "A change of container could invalidate the mass bound.",
  "sha256": "<reviewed fingerprint>"
}
```

Give the exact domain for every parameter and the standing of every
hypothesis. For a proof, use `specialisation`, `general`, the receiving
proof's qualified event ID and its *local* result. A general proof
carries assumptions as `symbolic` hypotheses and can discharge others
through `derived` support. For a case use `application`, the actual scope,
the qualified event and the imported alias. Its standing must match the
basis in that application.

| Premise basis | Standing | Strongest permitted case claim |
| --- | --- | --- |
| Stipulation or simulation | `conditional` | Conditional |
| Open | `open` | Conditional |
| Measurement or citation from an evidence event | `current` | Supported |
| Derivation or proof | `derived` | Supported |

The routes check whether an input remains active at the use. A withdrawn
or expired basis cannot support the application. The checker also rejects
explicit failure markers such as `UNRESOLVED` in substitutions or
`expired` in reasons. It cannot detect every possible expression of these
conditions in prose. Record revisions in the plan and update the standing
when the evidence changes. Establish empirical validity independently.

To record a reviewed binding, call
`proof_links.use_version(item, step, use, by)` with the import record,
the consuming event, its use record including the review, and local
events by ID. This binds the provider's reviewed version, the direction
of use, consumer conclusion, sources, substitution, premises and the
other review fields. Renew the provider version and then each affected
use in dependency order. Recheck every downstream export whose upstream
imports have changed. The version identifies the reviewed inputs. It
cannot establish the truth of a reviewed mathematical judgement.
