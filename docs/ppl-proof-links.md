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
