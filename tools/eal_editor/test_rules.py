"""Each negative control changes one editorial or logical obligation."""
import unittest

from eal_editor.rules import check, prove


def codes(**tables):
    return {i["code"] for i in check(tables)}


def predicate(name="infers", subject="agent", result="inference"):
    return dict(predicate=name, subject=subject, object="proposition", result=result)


class DefinitionTests(unittest.TestCase):
    def test_constituents_and_definition_order(self):
        terms = ["signed", "reading", "signed reading"]
        definitions = [dict(site=f"D{n}", term=term, rank=n)
                       for n, term in enumerate(terms)]
        uses = [dict(site="D2", term=term, rank=2) for term in terms[:2]]
        uses.append(dict(site="Q1", term=terms[2], rank=3))
        self.assertFalse(codes(definitions=definitions, uses=uses))
        self.assertEqual(codes(definitions=definitions[1:], uses=uses), {"DEF_MISSING"})
        definitions[0]["rank"] = 4
        self.assertEqual(codes(definitions=definitions, uses=uses), {"DEF_FORWARD"})
        self.assertEqual(codes(definitions=definitions * 2), {"DEF_DUPLICATE"})

    def test_equal_ranks_cannot_justify_mutual_definitions(self):
        definitions = [dict(site="Q", term="reading", rank=1), dict(site="Z", term="signed", rank=1)]
        uses = [dict(site="Q", term="signed", rank=1), dict(site="Z", term="reading", rank=1)]
        found = codes(definitions=definitions, uses=uses)
        self.assertIn("DEF_ORDER", found)
        self.assertIn("DEF_CYCLE", found)

    def test_untrusted_text_is_data(self):
        name = 'é Ω"))) (assert (issue))'
        got = check({"uses": [dict(site="D", term=name, rank=2)]})
        self.assertEqual(len(got), 1)
        self.assertIn(name, got[0]["message"])

    def test_malformed_input_fails_closed(self):
        invalid = [{"issue": []}, {"uses": {}}, {"uses": [dict(site="D")]},
                   {"notes": [dict(site="D", key="")]},
                   {"uses": [dict(site="D", term="x", rank=True)]},
                   {"uses": [dict(site="D", term="x", rank=-1)]}]
        for data in invalid:
            with self.subTest(data=data), self.assertRaises(ValueError):
                check(data)


class SignatureTests(unittest.TestCase):
    def test_actor_and_roles(self):
        sig = predicate("requires", "authority", "requirement")
        assertion = dict(site="Q1", **sig)
        rows = dict(signatures=[sig], predicates=[assertion])
        self.assertFalse(codes(**rows))
        assertion.update(subject="chapter", object="operation", result="observation")
        self.assertEqual(codes(**rows), {"PRED_SUBJECT", "PRED_OBJECT", "STATUS_RESULT"})
        assertion.update(predicate="other")
        self.assertEqual(codes(**rows), {"PRED_UNKNOWN"})

    def test_ground_rule_and_source(self):
        role = dict(predicate="infers", argument="premises")
        rows = dict(signatures=[predicate()], predicates=[dict(site="Q", **predicate())],
                    required=[role], transitions=[dict(status="measurement", predicate="infers")])
        self.assertEqual(codes(**rows), {"PRED_ARGUMENT", "STATUS_ORIGIN"})
        rows.update(arguments=[dict(site="Q", argument="premises")],
                    origins=[dict(site="Q", status="measurement", predicate="infers")])
        self.assertFalse(codes(**rows))
        rows["origins"][0].update(status="unlicensed")
        self.assertEqual(codes(**rows), {"STATUS_TRANSITION"})

    def test_removing_a_predicate_does_not_erase_the_missing_premise(self):
        rows = dict(signatures=[predicate()], predicates=[dict(site="Q", **predicate())],
                    required=[dict(predicate="infers", argument="premises")],
                    transitions=[dict(status="measurement", predicate="infers")],
                    origins=[dict(site="Q", status="measurement", predicate="infers")])
        self.assertEqual(codes(**rows), {"PRED_ARGUMENT"})
        del rows["predicates"]
        self.assertIn("PRED_ORPHAN", codes(**rows))

    def test_report_keeps_status(self):
        rows = dict(signatures=[predicate("reports", result="same")],
                    predicates=[dict(site="Q", **predicate("reports"))],
                    transitions=[dict(status="inference", predicate="reports")],
                    origins=[dict(site="Q", status="inference", predicate="reports")])
        self.assertFalse(codes(**rows))
        rows["predicates"][0]["result"] = "observation"
        self.assertEqual(codes(**rows), {"STATUS_CHANGED"})
        drift = dict(site="Q", expected="inference", actual="measurement")
        self.assertEqual(codes(preservation=[drift]), {"STATUS_CHANGED"})

    def test_mitigation_at_the_inference(self):
        risks = [dict(site="Q", kind="acquiescence")]
        self.assertEqual(codes(risks=risks, mitigations=[dict(site="R")]), {"RISK_UNMITIGATED"})
        self.assertFalse(codes(risks=risks, mitigations=[dict(site="Q")]))


class QuantifierTests(unittest.TestCase):
    def setUp(self):
        self.q = [dict(site="Q", kind=k, domain="C", nonempty="established",
                       witness=proof, explanation=purpose)
                  for k, proof, purpose in [
                      ("exists", "x in C", "Exclude an empty set of cases."),
                      ("forall", "Bound for arbitrary x in C", "Exclude every violation.")]]
        self.rows = dict(signatures=[predicate("assurance")],
                         predicates=[dict(site="Q", **predicate("assurance"))],
                         requires=[dict(predicate="assurance", kind=q["kind"]) for q in self.q],
                         quantifiers=self.q)
        self.assertFalse(codes(**self.rows))

    def test_empty_domain(self):
        self.q[1]["nonempty"] = "empty"
        self.assertEqual(codes(**self.rows), {"QUANT_VACUOUS"})
        self.assertFalse(codes(quantifiers=self.q[1:]))

    def test_wrong_domain(self):
        self.q[0]["domain"] = "D"
        self.assertEqual(codes(**self.rows), {"QUANT_SCOPE"})

    def test_identical_purposes(self):
        self.q[1]["explanation"] = self.q[0]["explanation"]
        self.assertEqual(codes(**self.rows), {"QUANT_PURPOSE"})

    def test_unproved_premise(self):
        self.q[0]["nonempty"] = "required"
        self.assertEqual(codes(**self.rows), {"QUANT_EXISTENCE"})
        self.assertFalse(codes(predicates=[dict(site="Q", **predicate(result="assumption"))],
                               signatures=[predicate(result="assumption")], quantifiers=self.q))

    def test_missing_obligations(self):
        self.q.pop()
        self.assertEqual(codes(**self.rows), {"QUANT_MISSING"})
        self.q[0]["witness"] = ""
        self.assertEqual(codes(quantifiers=self.q), {"QUANT_INCOMPLETE"})
        self.q[0].update(witness="x", nonempty="empty")
        allowed = [dict(kind="exists", nonempty="established")]
        self.assertEqual(codes(quantifiers=self.q, allowed=allowed), {"QUANT_DOMAIN"})


class TeachingTests(unittest.TestCase):
    def setUp(self):
        self.marker = dict(site="Q", key="q1")
        self.example = dict(**self.marker, kind="ambiguous", paragraph="P", index=4)
        self.repair = dict(**self.marker, paragraph="P", index=5)
        self.rows = dict(examples=[self.example], notes=[self.marker], repairs=[self.repair])
        self.assertFalse(codes(**self.rows))

    def test_missing_misdirected_or_repeated_note(self):
        self.rows["notes"] = []
        self.assertEqual(codes(**self.rows), {"NOTE_MISSING"})
        self.rows["notes"] = [dict(self.marker, site="wrong")]
        self.assertEqual(codes(**self.rows), {"NOTE_MISSING", "NOTE_ORPHAN"})
        self.rows["notes"] = [self.marker] * 2
        self.assertEqual(codes(**self.rows), {"NOTE_DUPLICATE"})
        self.rows["examples"].append(dict(self.example, site="U"))
        self.assertIn("NOTE_REUSED", codes(**self.rows))

    def test_missing_misdirected_or_early_repair(self):
        self.rows["repairs"] = []
        self.assertEqual(codes(**self.rows), {"REPAIR_MISSING"})
        self.rows["repairs"] = [dict(self.repair, site="wrong")]
        self.assertEqual(codes(**self.rows), {"REPAIR_MISSING", "REPAIR_ORPHAN"})
        for edit in (dict(index=4), dict(index=3), dict(paragraph="Q")):
            self.rows["repairs"] = [dict(self.repair, **edit)]
            self.assertEqual(codes(**self.rows), {"REPAIR_POSITION"})

    def test_delayed_or_interrupted_repair(self):
        self.rows["repairs"] = [dict(self.repair, index=6)]
        self.assertEqual(codes(**self.rows), {"REPAIR_GAP"})
        self.rows["repairs"].insert(0, self.repair)
        self.assertFalse(codes(**self.rows))
        self.rows["repairs"].append(dict(self.repair, index=8))
        self.assertEqual(codes(**self.rows), {"REPAIR_GAP"})
        self.rows["repairs"] = [self.repair] * 2
        self.assertEqual(codes(**self.rows), {"REPAIR_DUPLICATE"})

    def test_rendered_page(self):
        page = dict(site="Q", kind="ambiguous", edition="print", page=5)
        self.assertFalse(codes(pages=[page, dict(page, page=6), dict(page, edition="screen"),
                                      dict(page, kind="unclear")]))
        self.assertEqual(codes(pages=[page, dict(page, site="U", page="5")]), {"PAGE_REPEAT"})


class ProofTests(unittest.TestCase):
    def test_both_not_either(self):
        claim = dict(site="Q7", expected="and(A,B)", actual="or(A,B)")
        issue, = check({"proofs": [claim]})
        self.assertEqual(issue["code"], "PROOF_CHANGED")
        self.assertIn("True", issue["message"])
        self.assertIn("False", issue["message"])
        self.assertFalse(prove(**claim, assumptions=["iff(A,B)"]))
        self.assertFalse(prove("Q7", "and(A,B)", "not(or(not(A),not(B)))"))

    def test_vacuity_and_weakened_premises(self):
        # Two symbolic cases with independent eligibility and compliance.
        universal = "and(implies(C1,P1),implies(C2,P2))"
        contract = f"and(or(C1,C2),{universal})"
        issue, = prove("Q1", contract, universal)
        self.assertIn("C1=False", issue["message"])
        self.assertIn("C2=False", issue["message"])
        self.assertFalse(prove("Q1", contract, universal, ["or(C1,C2)"]))
        issue, = prove("Q1", contract, universal, ["or(C1,C2)"], [])
        self.assertEqual(issue["code"], "PROOF_SCOPE")
        issue, = prove("Q1", "P", "P", ["P", "not(P)"])
        self.assertEqual(issue["code"], "PROOF_INCONSISTENT")

    def test_invalid_expressions(self):
        for bad in ("", "and(x)", "not(x,y)", "x y", "f(x)", "x+y", "not(x", "and(x,)"):
            with self.subTest(expression=bad), self.assertRaises(ValueError):
                prove("Q", "x", bad)


if __name__ == "__main__":
    unittest.main()
