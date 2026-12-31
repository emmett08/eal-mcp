"""Mutation tests for the observation-to-decision and stage review contracts."""
from copy import deepcopy
from pathlib import Path
import unittest

from core import Problem, load_json
from main import frontend
from practice import check

EXAMPLES = Path(__file__).resolve().parents[2] / "examples" / "ppl"


class PracticeTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.plan = frontend("parse", (EXAMPLES / "board.ppl").read_bytes())
        cls.review = load_json((EXAMPLES / "board.practice.json").read_text(encoding="utf-8"))

    def setUp(self):
        self.steps = deepcopy(self.plan["steps"])
        self.by = {s["id"]: s for s in self.steps}
        self.spec = deepcopy(self.review)
        self.application = self.spec["applications"]["verdict"]
        self.stages = self.spec["stages"]

    def reject(self, code, step=None):
        with self.assertRaises(Problem) as caught:
            check(self.steps, self.spec)
        issue = caught.exception.issue
        self.assertEqual(issue["code"], "PPL_" + code, issue)
        if step:
            self.assertEqual(issue["step"], step)
            self.assertEqual(issue["line"], self.by[step]["line"])

    def test_board_covers_both_sources_of_stage_obligations(self):
        self.assertEqual(check(self.steps, self.spec), {
            "applications": 1, "stages": 10, "assessed": 26, "excluded": 4, "controls": ["design"]})
        for name in self.review["stages"]:
            with self.subTest(stage=name):
                record = self.stages.pop(name)
                self.reject("STAGES")
                self.stages[name] = record
        self.stages["invented"] = {}
        self.reject("STAGES")

    def test_material_roles_require_review_without_any_stage_anchor(self):
        for role in ("problem", "derive", "demonstrate", "revise", "transfer",
                     "apply", "procedure", "evidence", "challenge"):
            with self.subTest(role=role):
                probe = dict(self.by["verdict"], id="probe", role=role, anchors=[])
                self.steps.append(probe)
                if role == "apply":
                    self.spec["applications"]["probe"] = self.application
                self.reject("STAGES")
                self.spec["applications"].pop("probe", None)
                self.steps.pop()

    def test_catalogue_test_and_occurrence_are_distinct(self):
        self.by["habit"]["anchors"].extend(["risk:board.Design", "fallacy:RA096"])
        self.reject("CATEGORIES", "habit")
        self.stages["habit"]["fallacy"] = {"excluded": "A reviewer checked the calculation."}
        self.reject("EXCLUSION", "habit")
        self.stages["habit"]["fallacy"] = dict(self.stages["habit"]["bias"],
                                              why="The calculation assumes that every fault is single.")
        self.assertEqual(check(self.steps, self.spec)["assessed"], 27)

    def test_local_mechanisms_do_not_manufacture_a_bias(self):
        for tags, category in [(["fallacy:RA096"], "fallacy"), (["risk:board.Gap"], "risk"),
                               (["risk:board.Gap", "interacts:board.Selection"], "interaction")]:
            steps = [{"role": "challenge", "id": "gap", "anchors": tags, "needs": []},
                     dict(self.by["design"], challenge="gap", needs=["gap"])]
            record = {k: {"excluded": "No such mechanism is stipulated here."}
                      for k in ("bias", "failure", "interaction")}
            record[category] = {"challenge": "gap", "mitigation": "design",
                                "why": "The missing cases could change the choice."}
            report = check(steps, {"applications": {}, "stages": {"gap": record}})
            self.assertEqual(report["assessed"], 1)

    def test_no_silent_omission_or_extra_application(self):
        del self.spec["applications"]["verdict"]
        self.reject("APPLICATIONS")
        self.spec["applications"] = dict(self.review["applications"], other=self.application)
        self.reject("APPLICATIONS")
        self.spec["unexpected"] = "field"
        self.reject("PRACTICE")

    def test_every_transition_requires_a_reason(self):
        for key in ("calculation", "decision", "check", "limit"):
            with self.subTest(key=key):
                original = self.application.pop(key)
                self.reject("APPLICATION", "verdict")
                self.application[key] = " "
                self.reject("APPLICATION", "verdict")
                self.application[key] = original
        for inputs in ({"duty": "Only one premise."}, {"duty": "Rule.", "paired": "-"},
                       {"duty": "Rule.", "onlyOpen": "Expired."}, {}):
            with self.subTest(inputs=inputs):
                self.application["inputs"] = inputs
                self.reject("INPUT_MAPPING", "verdict")

    def test_proof_must_match_the_result_and_the_application(self):
        for proof, result in (("choice", "CellNecessity"), ("same", "CellChoice"),
                              ("same", "CellNecessity"), ("equivalent", "CellChoice"), ([], "CellChoice")):
            with self.subTest(proof=proof, result=result):
                self.application.update(proof=proof, result=result)
                self.reject("APPLICATION_PROOF", "verdict")

    def test_exclusion_is_explicit_and_cannot_hide_an_anchor(self):
        del self.stages["duty"]["failure"]
        self.reject("CATEGORIES", "duty")
        self.stages["duty"]["failure"] = {"excluded": " "}
        self.reject("EXCLUSION", "duty")
        self.stages["duty"]["failure"] = {"excluded": "Stipulated."}
        self.stages["habit"]["bias"] = {"excluded": "Assume this is irrelevant."}
        self.reject("EXCLUSION", "habit")

    def test_no_mislabelled_or_unreviewed_challenge(self):
        self.by["habit"]["anchors"].remove("bias:H03.06")
        self.reject("MECHANISM")
        self.by["habit"]["anchors"] = []
        self.stages["habit"] = {k: {"excluded": "Stipulated."} for k in self.stages["habit"]}
        self.reject("MECHANISM", "habit")

    def test_control_links_cost_and_residual(self):
        assessment = self.stages["verdict"]["interaction"]
        for key, value, code in (("challenge", "paired", "MECHANISM"),
                                 ("mitigation", "offered", "MITIGATION"),
                                 ("why", "-", "ASSESSMENT")):
            with self.subTest(key=key):
                original, assessment[key] = assessment[key], value
                self.reject(code, "verdict")
                assessment[key] = original
        for key in ("challenge", "control", "justification", "cost", "residual"):
            with self.subTest(key=key):
                original = self.by["design"].pop(key)
                self.reject("MITIGATION")
                self.by["design"][key] = original

    def test_residual_cannot_use_an_unrelated_finding(self):
        self.by["untested"]["needs"] = ["verdict"]
        self.reject("RESIDUAL", "untested")

    def test_additional_stage_is_reviewable(self):
        self.stages["noCommon"] = self.stages["verdict"]
        self.assertEqual(check(self.steps, self.spec)["stages"], 11)
