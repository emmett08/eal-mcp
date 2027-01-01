# Versioned mathematics in extended Toulmin outlines

A controller may choose a command separately for each input if its implementation permits every table. A receiver restricted to a single constant command needs one command common to all inputs. The same result about independent choices cannot justify both designs.

The [earlier outline](../examples/eto/mathematics/actions.eto) states the implementation assumption. The [receiving outline](../examples/eto/mathematics/abstraction.eto) applies the result to a message, adds a local assumption about the channel and identifies the restriction that defeats the application.

## Declaration and use

Place the following references in the final machine group alongside other ETO references. The parser retains the order of references. The order within the group has no effect on dependency checking.

| Example | Meaning | Parser alternative |
|---|---|---|
| `math:actions.Menu@1` | Declare revision 1 of a definition on D, with `def:actions.Menu` on that entry. | `mathDeclaration` |
| `math:actions.Choice@3` | Declare revision 3 of a result on C, including the root. Use a claim for a lemma, theorem, proposition, equation or corollary. | `mathDeclaration` |
| `assumption:actions.Tables@2` | Declare a premise on A. State the exact condition and its scope in the proposition. | `assumptionDeclaration` |
| `applies:actions.Choice@3` | Use a mathematical result or definition at its stated revision. For a definition include the matching `uses:` on the same entry. | `mathApplication` |
| `requires:actions.Tables@2` | Depend on an assumption at its stated revision. | `assumptionDependency` |

The qualified name is `topic.Name` with the [usual ETO spelling](development.md#check-the-standalone-eto-grammar). Append `@` and a positive decimal integer without leading zeroes. The revision belongs to the named item. It is independent of chapter numbering, file names, line numbers, grammar versions and the repository commit. There is no implicit latest revision.

Each qualified name has one active versioned declaration in the ordered sources. Each entry can own at most one versioned item. Give independently withdrawable premises separate A entries. A use must follow its declaration, including within one file. Self-dependencies, later targets, missing or duplicate owners, mismatched kinds and stale revisions fail resolution. The local look-ahead for `uses:` never applies to `applies:` or `requires:`.

A declaration can itself depend on earlier mathematics and assumptions. A use must state **all** the `requires:` references on its target, with exactly the same names and revisions. This rule also applies when the target is an assumption. Since each declaration has already been checked, inherited dependencies remain explicit at every later application. A single occurrence of a shared assumption suffices. Additional local assumptions are permitted.

For example, `actions.Tables@2` depends on `actions.Finite@1`. The result `actions.Choice@3` depends on both. The following application also needs an intact channel.

```text
    W₁ A command can be selected for each message (applies:actions.Choice@3, requires:actions.Tables@2, requires:actions.Finite@1, requires:abstraction.Channel@1).
```

Omitting the finite-input assumption fails even if another valid assumption replaces it. An assumption absent from the supplied evidence leaves the engineering conclusion conditional. If the receiver is restricted to a constant output, withdraw the unrestricted-table premise and test the intersection across all messages. Simply deleting the premise from this application is invalid.

## Check a revision

Pass the sources in reading order to [ETOReferences](../examples/eto/ETOReferences.java). The existing `resolve` method checks the current sources and returns links to the declaring entries, with the original reference, file, line and column. Use `resolveVersioned` to compare successive editions. Its last argument supplies previously reviewed bindings keyed by the qualified name.

```java
var first = ETOReferences.resolveVersioned(
        List.of(actions, abstraction), Map.of(), Map.of(), Map.of());
var next = ETOReferences.resolveVersioned(
        List.of(revisedActions, revisedAbstraction), Map.of(), Map.of(), first.bindings());
```

The baseline records the declaration kind, exact body, revision, assumption references and source location. At an unchanged revision, editing the body, including its annotations, fails. Moving the declaration or renumbering its label leaves the body unchanged. A lower revision fails. Changing the kind requires a distinct name. An increased revision requires every direct consumer to cite the new revision, including dependent declarations. A deleted declaration cannot satisfy a current use. The previous bindings supply a comparison only. They never supply missing declarations.

The comparison covers the declaring entry. It does not compare an entire proof subtree, an external mathematical source or every use in an earlier edition. Retain source digests and verify the proof, substitution, applicability and evidence separately. Use existing proof, justification and bibliographic references at their proper sites. A revision number alone cannot establish mathematical equivalence.

## Check a PPL manuscript

The [PPL reader](../examples/ppl/PPLFrontend.java) preserves these references in each ETO source index. A single chapter checks local declarations and reports `math_providers: requires manuscript check` for external references. A [manuscript check](ppl-manuscript.md) resolves all declarations and uses across the chapters in manuscript order. Within each chapter, the first citation of each outline in the plan determines document order. Entries within an outline follow source line order. Reordering keys in the JSON contract has no effect. Retain the pinned ETO documents. The PPL check compares current references and document digests. Use the Java baseline comparison separately when reviewing an edit.

Keep these ETO references out of the PPL `anchors` list. The existing `builds:` link still identifies a teaching dependency, `uses:` still identifies a meaning, and [proof imports](ppl-proof-links.md) still establish the mapping between a provider and a local application. Unversioned definitions keep their existing rules. Once a definition has a revision, every `uses:` referring to it in the checked sources must carry the matching `applies:` in the same group. Move introductory uses after the declaration when migrating a definition.

Run `sh tools/regenerate-parser.sh --check` to generate the temporary ETO recognisers and exercise both outlines, the resolver, PPL indexing and the adverse cases. EAL/4 execution and the PPL/1 grammar are unchanged.
