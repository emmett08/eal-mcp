"""Change source and plan together to test semantics beyond hashes and coverage."""
import unittest

from core import Graph, Problem
import sources


def event(name, role, site, anchors="", needs="", **fields):
    return dict(id=name, role=role, sources=["eto:m." + site], anchors=anchors.split(),
                needs=needs.split(), line=1, column=5, **fields)


class OccurrenceTests(unittest.TestCase):
    def setUp(self):
        # The two occurrences deliberately share codes. Code lookup alone
        # cannot tell which assistant is under review.
        self.a = event("author", "challenge", "G1",
                       "risk:m.Author failure:F15.11 fallacy:RA096 assessment:m.Audit")
        self.u = event("review", "mitigate", "W1",
                       "mitigation:M15 mitigates:m.Author assessment:m.Check",
                       "author", challenge="author")
        self.b = event("judge", "challenge", "G2",
                       "risk:m.Judge failure:F15.11 fallacy:RA096 interacts:m.Author", "review")
        self.v = event("repeat", "mitigate", "W2",
                       "mitigation:M15 mitigates:m.Judge residual:m.Bias remains:m.Judge",
                       "judge", challenge="judge")
        self.limit = event("uncertainty", "limit", "Q1",
                           "residual:m.Omission remains:m.Author", "review")
        self.steps = [self.a, self.u, self.b, self.v, self.limit]
        self.index = {s["sources"][0]: list(s["anchors"]) for s in self.steps}

    def resolve(self, complete=True):
        graph = Graph(self.steps, set(), set(), [])
        symbols = {"proofs": {}, "statements": {}}
        return sources.resolve(graph, symbols, (self.index, {}, {}), complete=complete)

    def reject(self, step, code="PPL_RISK_LINK"):
        for complete in (True, False):
            with self.subTest(complete=complete):
                with self.assertRaises(Problem) as caught:
                    self.resolve(complete)
                self.assertEqual(caught.exception.issue["code"], code)
                self.assertEqual(caught.exception.issue["step"], step["id"])

    def test_same_failure_and_control_codes_distinct_occurrences(self):
        trace = self.resolve()
        self.assertEqual(trace["anchor_uses"]["mitigation:M15"], ["review", "repeat"])
        self.assertEqual(trace["anchor_uses"]["mitigates:m.Judge"], ["repeat"])
        kinds = {a.split(":")[0] for _, a in trace["anchors"]}
        extra = {"risk", "fallacy", "mitigates", "remains", "interacts", "assessment"}
        self.assertTrue(extra <= kinds)
        self.assertEqual(sources.ANCHOR_KINDS - sources.KINDS, extra)

    def test_control_names_a_real_but_different_challenge(self):
        self.v.update(challenge="author", needs=["author"])
        self.reject(self.v)

    def test_control_target_swapped_even_in_outline(self):
        self.v["anchors"] = self.index["eto:m.W2"] = [
            "mitigation:M15", "mitigates:m.Author", "residual:m.Bias", "remains:m.Author"]
        self.reject(self.v)

    def test_unqualified_control_cannot_discharge_a_named_risk(self):
        self.u["anchors"] = self.index["eto:m.W1"] = ["mitigation:M15"]
        self.reject(self.u)

    def test_residual_cannot_name_some_other_reviewed_control(self):
        self.b["anchors"].remove("interacts:m.Author")
        self.index["eto:m.G2"].remove("interacts:m.Author")
        self.b["needs"] = []
        self.limit["needs"] = ["repeat"]
        self.reject(self.limit)

    def test_residual_on_control_must_name_its_own_risk(self):
        # Even if review is upstream of repeat, its residual cannot be
        # attributed to repeat. Each ETO occurrence still has a mapping.
        self.v["sources"].append("eto:m.Q1")
        self.v["anchors"].extend(self.limit["anchors"])
        self.reject(self.v)

    def test_same_site_residual_needs_its_control_when_taught_separately(self):
        residual = self.v["anchors"][2:]
        self.v["anchors"] = self.v["anchors"][:2]
        later = event("scope", "limit", "W2", " ".join(residual), "repeat")
        self.steps.append(later)
        self.resolve()
        later["needs"] = ["review"]
        self.reject(later)

    def test_interaction_needs_more_than_textual_order(self):
        self.b["needs"] = []
        self.reject(self.b)

    def test_live_transitive_control_but_no_link_through_revision(self):
        via = event("via", "derive", "W1", needs="review")
        self.steps.insert(2, via)
        self.limit["needs"] = self.b["needs"] = ["via"]
        self.resolve()
        via["role"] = "revise"
        self.reject(self.b)

    def test_separating_assessment_from_owner_preserves_coverage_but_fails(self):
        assessment = self.a["anchors"].pop()
        self.b["sources"].append("eto:m.G1")
        self.b["anchors"].append(assessment)
        self.reject(self.a)

    def test_unrelated_occurrences_cannot_be_merged_into_one_challenge(self):
        self.b["sources"].append("eto:m.G1")
        self.b["anchors"].extend(["risk:m.Author", "assessment:m.Audit"])
        self.reject(self.b)

    def test_repeat_of_one_risk_has_no_unique_challenge(self):
        duplicate = dict(self.a, id="second")
        self.steps.insert(2, duplicate)
        self.reject(duplicate)

    def test_identical_names_in_another_document_do_not_match(self):
        self.v["sources"] = ["eto:other.W2"]
        self.index["eto:other.W2"] = self.index.pop("eto:m.W2")
        self.reject(self.v)

    def test_assessment_requires_an_appropriate_role(self):
        bad = event("prose", "derive", "G1", "assessment:m.Audit")
        self.steps.append(bad)
        self.reject(bad, "PPL_ANCHOR")

    def test_legacy_codes_are_still_accepted(self):
        self.a["anchors"] = ["bias:H03.04", "failure:F15.11", "interaction:I21"]
        self.u["anchors"] = ["mitigation:M15"]
        self.limit["anchors"] = ["residual:m.Omission"]
        self.steps = [self.a, self.u, self.limit]
        self.index = {s["sources"][0]: s["anchors"] for s in self.steps}
        self.resolve()
