"""Regression tests for the independent inventories of claims and definitions."""
import unittest
from copy import deepcopy

from eal_editor import rules, typed


class Derivations(unittest.TestCase):
    def setUp(self):
        self.expected = {"reading": ("measures", "test", ""),
                         "model": ("assumes", "test", ""),
                         "bound": ("infers", "service", "reading model")}
        self.options = dict(expected=self.expected, guards={"bound": ["assumption"]},
                            layers=["eto", "page"])
        self.registers = dict(signatures=[], transitions=[], required=[])
        self.rows = []
        for key, obj, source, expressed, args, phrase in [
            ("reading", "quantity", "measurement", "measurement",
             {"unit": "V"}, "The engineer measured the voltage."),
            ("model", "proposition", "assumption", "assumption",
             {"scope": "steady operation"}, "The engineer assumed constant resistance."),
            ("bound", "proposition", "measurement", "inference",
             {"rule": "Use the voltage and current."}, "The engineer inferred the resistance.")]:
            op, branch, parents = self.expected[key]
            self.registers["signatures"].append(
                dict(predicate=op, subject="agent", object=obj, result=expressed))
            self.registers["transitions"].append(dict(predicate=op, status=source))
            self.registers["required"].extend(dict(predicate=op, argument=a) for a in args)
            claim = dict(predicate=op, subject=["agent", "engineer"], object=[obj, phrase],
                         source=source, expressed=expressed, arguments=args, grounds=phrase,
                         quantifiers=[])
            self.rows.append(dict(id=key, type=claim, branch=branch, parents=parents.split(),
                                  eto=[key, phrase], page=["p1", phrase],
                                  stages=dict(eto=expressed, page=expressed)))

    def codes(self, rows=None):
        issues = typed.check_claims(self.registers, self.rows if rows is None else rows,
                                    **self.options)
        return {i["code"] for i in issues}

    def test_inventory_cannot_shrink_with_the_input(self):
        self.assertFalse(self.codes())
        self.assertEqual(self.codes([]), {"CLAIM_MISSING"})
        self.assertEqual(self.codes(self.rows[1:]), {"CLAIM_MISSING", "CLAIM_PARENT"})
        self.assertEqual(self.codes(self.rows * 2), {"CLAIM_DUPLICATE"})
        self.assertEqual(self.codes([*self.rows, {"id": "unregistered"}]), {"CLAIM_EXTRA"})

    def test_incomplete_or_changed_claim(self):
        for field in self.rows[-1]["type"]:
            with self.subTest(missing=field):
                rows = deepcopy(self.rows)
                del rows[-1]["type"][field]
                self.assertIn("CLAIM_INCOMPLETE", self.codes(rows))
        for field, value, code in [("subject", ["agent", " "], "CLAIM_INCOMPLETE"),
                                   ("object", ["quantity", "resistance"], "PRED_OBJECT"),
                                   ("arguments", {"rule": "TBD"}, "CLAIM_INCOMPLETE"),
                                   ("arguments", {"rule": "r", "other": "x"}, "CLAIM_ARGUMENTS"),
                                   ("arguments", {}, "PRED_ARGUMENT"),
                                   ("predicate", "measures", "CLAIM_PREDICATE"),
                                   ("source", "assumption", "STATUS_PARENT"),
                                   ("expressed", "measurement", "STATUS_RESULT")]:
            with self.subTest(field=field, value=value):
                rows = deepcopy(self.rows)
                rows[-1]["type"][field] = value
                self.assertIn(code, self.codes(rows))

    def test_ordered_premises_and_guard_types(self):
        for parents in [["reading"], ["model", "reading"], ["reading", "model", "unknown"]]:
            self.rows[-1]["parents"] = parents
            self.assertIn("CLAIM_PREMISES", self.codes())
        self.rows[-1]["parents"] = ["reading", "model"]
        self.options["guards"]["bound"] = ["measurement"]
        self.assertEqual(self.codes(), {"STATUS_PARENT"})

    def test_cycle_even_when_inventory_also_changed(self):
        self.expected["reading"] = ("measures", "test", "bound")
        self.rows[0]["parents"] = ["bound"]
        self.assertIn("CLAIM_CYCLE", self.codes())

    def test_restatement_binds_the_right_source(self):
        self.expected["summary"] = ("reports", "service", "bound")
        self.registers["signatures"].append(dict(predicate="reports", subject="agent",
                                                  object="proposition", result="same"))
        self.registers["transitions"].append(dict(predicate="reports", status="inference"))
        self.registers["required"].append(dict(predicate="reports", argument="source_ref"))
        row = deepcopy(self.rows[-1])
        row.update(id="summary", parents=["bound"])
        row["type"].update(predicate="reports", source="inference",
                           arguments={"source_ref": "bound"})
        self.rows.append(row)
        self.assertFalse(self.codes())
        row["type"]["arguments"]["source_ref"] = "reading"
        self.assertEqual(self.codes(), {"CLAIM_REFERENCE"})

    def test_branch_binding_and_representation_status(self):
        for key, value, code in [("branch", "test", "CLAIM_BRANCH"),
                                 ("eto", ["c1", ""], "CLAIM_BINDING"),
                                 ("page", None, "CLAIM_BINDING"),
                                 ("stages", {"eto": "inference"}, "CLAIM_LAYERS"),
                                 ("stages", {"eto": "inference", "page": "measurement"},
                                  "STATUS_CHANGED")]:
            with self.subTest(field=key):
                rows = deepcopy(self.rows)
                rows[-1][key] = value
                self.assertIn(code, self.codes(rows))

    def test_witness_dependency(self):
        kind = "exists_forall"
        self.registers["allowed"] = [dict(kind=kind, nonempty="established")]
        q = dict(kind=kind, domain="settings and resistor pairs", witness="0.5 A",
                 dependencies="uniform", nonempty="established",
                 counterexample="Every setting fails for some pair.",
                 explanation="Choose before learning which pair is installed.")
        self.rows[-1]["type"]["quantifiers"].append(q)
        self.assertIn("CLAIM_QUANTIFIERS", self.codes())
        self.options["quantifiers"] = {"bound": [kind]}
        self.assertFalse(self.codes())
        q["dependencies"] = "pointwise"
        self.assertIn("QUANT_WITNESS", self.codes())
        del q["counterexample"]
        self.assertIn("CLAIM_INCOMPLETE", self.codes())
        self.rows[-1]["type"]["quantifiers"].clear()
        self.assertIn("CLAIM_QUANTIFIERS", self.codes())

    def test_invalid_inventory(self):
        del self.options["guards"]["bound"]
        with self.assertRaises(ValueError):
            self.codes()
        with self.assertRaises(ValueError):
            typed.check_claims(self.registers, [], expected={}, layers=["eto"])


class Definitions(unittest.TestCase):
    def setUp(self):
        self.expected = {"signed": "D1", "reading": "D2", "signed reading": "D3",
                         "pair": "D4", "case": "D5"}
        self.components = {"signed reading": ["signed", "reading"], "pair": ["signed reading"]}
        self.facts = dict(definitions=[dict(site=s, term=k, rank=2*i+1)
                                       for i, (k, s) in enumerate(self.expected.items())],
                          uses=[dict(site="D3", term="signed", rank=4),
                                dict(site="D3", term="reading", rank=4),
                                dict(site="D4", term="signed reading", rank=6)])

    def issues(self):
        return typed.check_definitions(self.facts, expected=self.expected,
                                       components=self.components)

    def test_nested_component_missing_even_if_defined_elsewhere(self):
        self.assertFalse(self.issues())
        del self.facts["uses"][0]
        issue, = self.issues()
        self.assertEqual((issue["site"], issue["code"]), ("D3", "DEF_COMPONENT"))
        self.assertIn("on signed.", issue["message"])

    def test_unused_owner_must_still_exist(self):
        self.facts["definitions"].pop()
        self.assertEqual(self.issues()[0]["code"], "DEF_MISSING")
        self.facts["definitions"].append(dict(site="D8", term="case", rank=9))
        self.assertEqual(self.issues()[0]["code"], "DEF_OWNER")
        self.facts["definitions"].append(dict(site="D9", term="report", rank=11))
        self.assertIn("DEF_EXTRA", [i["code"] for i in self.issues()])

    def test_cycle_reports_the_path(self):
        self.facts["uses"].append(dict(site="D1", term="pair", rank=0))
        cycles = [i for i in self.issues() if i["code"] == "DEF_CYCLE"]
        self.assertEqual(len(cycles), 1)
        self.assertIn("pair → signed reading → signed → pair", cycles[0]["message"])

    def test_local_declarations_share_a_passage(self):
        for row in self.facts["uses"] + self.facts["definitions"]:
            row["site"] = "same"
        self.expected = dict.fromkeys(self.expected, "same")
        self.assertFalse(self.issues())

    def test_deep_chain(self):
        graph = {str(i): [str(i+1)] for i in range(2000)}
        self.assertFalse(list(rules.cycles(graph)))
        graph["2000"] = ["0"]
        cycle, = rules.cycles(graph)
        self.assertEqual(len(cycle), 2002)
