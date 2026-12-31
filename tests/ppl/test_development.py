"""Necessity and proof supply are separate checks."""
from types import SimpleNamespace
import unittest

from core import Problem
from development import check_order, control_record, unit


class DevelopmentTests(unittest.TestCase):
    def setUp(self):
        kinds = [
            ("task", "problem"), ("try", "recall"), ("gap", "recall"),
            ("ask", "question"), ("why", "recall"), ("term", "define"),
            ("rule", "state"), ("proof", "prove"), ("act", "apply"),
            ("trial", "recall"), ("found", "derive"), ("hint", "define"),
            ("change", "revise"), ("risk", "challenge"), ("control", "mitigate"),
            ("transfer", "transfer")]
        docs = {}
        by = {}
        for i, (key, role) in enumerate(kinds):
            by[key] = dict(id=key, role=role, text=key, line=i, column=1,
                           unit="intro" if i < 4 else "next", sources=["brief:t."+key])
            docs["brief:t."+key] = key
        by["rule"]["result"] = by["proof"]["result"] = "common"
        by["hint"]["text"] = "A hidden link"
        by["change"]["needs"] = ["found", "hint"]
        by["risk"]["mechanism"] = "consulting only favourable measurements"
        by["control"].update(challenge="risk", residual="shared instrument")
        for key in ("why", "proof"):
            by[key]["sources"] += ["eto:t.C1", "ejl:t.J"]
        docs["ejl:t.J"] = ["t.C1"]
        self.c = dict(graph=SimpleNamespace(steps=list(by.values()), optional=set(), shortcuts=[]),
                      by=by, index=(docs, {"t.C1": "t.C1"}, {}),
                      requirements=dict(before_theory=["intro"]))
        self.spec = dict(attempt="try", gap="gap", question="ask", application="act",
                         variation="change", transfer="transfer", introductions={"term":"why"},
                         lessons={"proof":dict(prompt="why", claim="eto:t.C1", kind="warrant")},
                         disclosures=[dict(trial="trial", finding="found", hint="hint",
                                           revision="change", conceal=["hidden link"])],
                         controls={"control":control_record(by["risk"],by["control"])})

    def reject(self, code):
        with self.assertRaises(Problem) as cm:
            unit(self.spec, self.c)
        self.assertEqual(cm.exception.issue["code"], code)

    def test_order_is_not_a_proof_premise(self):
        edges, report = unit(self.spec, self.c)
        self.assertIn(("why", "rule"), edges)
        self.assertIn(("why", "term"), edges)
        self.assertEqual(report["links"]["proof"]["reasons"], ["ejl:t.J"])
        self.assertNotIn("why", self.c["by"]["proof"].get("needs", []))
        route = list(self.c["by"])
        route.remove("why")
        route.insert(route.index("proof"), "why")
        with self.assertRaises(Problem):
            check_order(edges, route, "permuted")

    def test_generic_substitution(self):
        self.c["by"]["gap"]["text"] = "Try it"
        self.reject("PPL_MOTIVE")

    def test_detached_justification(self):
        self.c["index"][0]["ejl:t.J"] = ["t.C2"]
        self.reject("PPL_MOTIVE")

    def test_missing_use(self):
        self.spec["lessons"].clear()
        self.reject("PPL_MOTIVE")

    def test_shortcut(self):
        self.c["graph"].shortcuts.append(("try", "ask"))
        self.reject("PPL_TEACHING_ORDER")

    def test_early_hint(self):
        self.c["by"]["task"]["text"] = "Look for a HIDDEN LINK"
        self.reject("PPL_TEACHING_ORDER")

    def test_early_hint_in_instructions(self):
        self.c["by"]["trial"]["remedy"] = "Check the hidden   link"
        self.reject("PPL_TEACHING_ORDER")

    def test_detached_revision(self):
        self.c["by"]["change"]["needs"] = ["hint"]
        self.reject("PPL_DISCLOSURE")

    def test_relabelled_residual(self):
        self.c["by"]["control"]["residual"] = "different temperature"
        self.reject("PPL_CONTROL_SCOPE")

    def test_no_variation(self):
        self.spec["variation"] = "act"
        self.reject("PPL_VARIATION")

    def test_try_it_in_both_the_brief_and_plan(self):
        self.c["by"]["gap"]["text"] = self.c["index"][0]["brief:t.gap"] = "Try it."
        self.reject("PPL_MOTIVE")

    def strict_setup(self):
        from development import motivation_version, application_record
        by = self.c["by"]
        for key, text in (("gap", "The sum leaves two possibilities."),
                          ("try", "Write down both pairs."), ("why", "Which current is safe?")):
            by[key]["text"] = self.c["index"][0]["brief:t."+key] = text
        pair = dict(first="A total of ten can arise from three and seven.",
                    second="The same total can arise from four and six.",
                    capabilities={"proof": "Bound the power in each component."})
        pair["sha256"] = motivation_version(self.spec, by, "why", pair)
        self.spec["difficulties"] = {"why": pair}
        self.spec["introductions"]["hint"] = "trial"
        by["act"].update(result="common", scope="one pair", status="conditional",
                         premises={"reading": "stipulated: total of ten"})
        self.spec["applications"] = {
            "act": application_record(by["act"], by, self.spec["lessons"]["proof"])}
        unit(self.spec, self.c, strict=True)
        return pair

    def reject_strict(self, code):
        with self.assertRaises(Problem) as failure:
            unit(self.spec, self.c, strict=True)
        self.assertEqual(failure.exception.issue["code"], "PPL_" + code)

    def test_missing_difficulty(self):
        self.strict_setup()
        self.spec["difficulties"].clear()
        self.reject_strict("MOTIVE")

    def test_cosmetic_pair_even_after_review_digest_refresh(self):
        from development import motivation_version
        pair = self.strict_setup()
        pair["second"] = pair["first"].upper()+"!"
        pair["sha256"] = motivation_version(self.spec, self.c["by"], "why", pair)
        self.reject_strict("MOTIVE")

    def test_missing_capability(self):
        pair = self.strict_setup()
        pair["capabilities"].clear()
        self.reject_strict("MOTIVE")

    def test_reworded_prompt_requires_review(self):
        self.strict_setup()
        self.c["by"]["why"]["text"] = self.c["index"][0]["brief:t.why"] = "How many meters?"
        self.reject_strict("MOTIVE")

    def test_unmotivated_definition(self):
        self.strict_setup()
        self.spec["introductions"].clear()
        self.reject_strict("MOTIVE")

    def test_changed_application_requires_review(self):
        self.strict_setup()
        self.c["by"]["act"]["premises"]["reading"] = "stipulated: total of eleven"
        self.reject_strict("APPLICATION_REVIEW")

    def test_hint_in_new_contrast(self):
        from development import motivation_version
        pair = self.strict_setup()
        pair["second"] = "A hidden link carries the current."
        pair["sha256"] = motivation_version(self.spec, self.c["by"], "why", pair)
        self.reject_strict("TEACHING_ORDER")

    def test_warrant_must_belong_to_consuming_claim(self):
        self.strict_setup()
        self.c["requirements"]["proof_imports"] = {
            "earlier": {"uses": {"proof": {"warrant": "eto:t.W1", "review": {}}}}}
        self.c["index"][1]["t.W1"] = "t.C2"
        self.reject_strict("PROOF_SCOPE")
        self.c["index"][1]["t.W1"] = "t.C1"
        unit(self.spec, self.c, strict=True)
