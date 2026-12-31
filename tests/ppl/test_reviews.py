"""Test the external review boundary independently of the teaching order."""
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from core import Problem, load_json
from main import frontend
from sources import documents


EXAMPLE = Path(__file__).resolve().parents[2] / "examples/ppl/risks"


class ReviewTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.frontend = staticmethod(lru_cache(maxsize=32)(frontend))

    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.outline = (EXAMPLE / "circuit.eto").read_bytes()
        self.review = load_json((EXAMPLE / "review.json").read_text(encoding="utf-8"))
        self.findings = self.review["assessments"]

    def write(self, path, raw):
        (self.root / path).write_bytes(raw)
        return {"path": path, "sha256": sha256(raw).hexdigest()}

    def declarations(self):
        return {"eto:circuit": self.write("input.eto", self.outline),
                "review:circuit": self.write("review.json", json.dumps(self.review).encode())}

    def check(self, sources=None):
        return documents(self.root, self.declarations() if sources is None else sources, self.frontend)

    def reject(self, code, sources=None):
        with self.assertRaises(Problem) as caught:
            self.check(sources)
        self.assertEqual(caught.exception.issue["code"], code)

    def test_inventory_is_pinned_and_does_not_create_steps(self):
        files = self.declarations()
        index, _, _ = self.check(files)
        self.assertTrue(all(key.startswith("eto:circuit.") for key in index))
        self.reject("PPL_REVIEW", {"eto:circuit": files["eto:circuit"]})
        (self.root / "review.json").write_bytes(b"{}")
        self.reject("PPL_STALE", files)

    def test_missing_unused_and_blank_tests(self):
        for tests in ({}, {"RA096": "-"}, {"RA096": "Check contact", "RA052": "Converse?"}):
            with self.subTest(tests=tests):
                self.review["fallacies"] = tests
                self.reject("PPL_REVIEW")

    def test_check_the_occurrence_even_after_repinning(self):
        for field, new in (("site", "G3"), ("risk", "circuit.Verification"),
                           ("status", "proposed"), ("status", "observed"), ("basis", " ")):
            with self.subTest(field=field, value=new):
                record = self.findings["ContactCheck"]
                old, record[field] = record[field], new
                self.reject("PPL_ASSESSMENT")
                record[field] = old
        self.findings["Unused"] = self.findings["ContactCheck"]
        self.reject("PPL_REVIEW")
        self.findings.clear()
        self.reject("PPL_REVIEW")

    def test_duplicate_owners_and_wrong_topic(self):
        before = self.outline
        self.outline = before.replace(b"ConnectionReview", b"ContactCheck")
        self.reject("PPL_ASSESSMENT")
        self.outline = before.replace(b"assessment:circuit.", b"assessment:different.")
        self.reject("PPL_REVIEW")

    def test_assessment_of_a_test_without_an_occurrence(self):
        self.outline = "C₁ Check the inference (fallacy:RA096, assessment:circuit.ContactCheck).".encode()
        del self.findings["ConnectionReview"]
        self.findings["ContactCheck"].update(site="C1", risk=None, status="open")
        self.check()
        self.findings["ContactCheck"]["risk"] = "circuit.Contact"
        self.reject("PPL_ASSESSMENT")

    def test_control_and_residual_must_both_resolve_before_splitting_steps(self):
        before = self.outline
        for edge in (b"mitigates", b"remains"):
            with self.subTest(edge=edge):
                self.outline = before.replace(b", " + edge + b":circuit.Contact", b"")
                self.reject("PPL_SYNTAX")

    def test_effectiveness_requires_evidence_at_a_unique_location(self):
        control = self.findings["ConnectionReview"]
        control["status"] = "evaluated"
        self.reject("PPL_ASSESSMENT")
        # Synthetic locator only. The checker cannot assess the underlying study.
        source = self.write("observations.txt", b"Trial 1\nTrial 2\n")
        control["evidence"] = {"file": source, "marker": "Trial 1"}
        self.check()
        for marker in ("Trial", "Trial 3", ""):
            control["evidence"]["marker"] = marker
            self.reject("PPL_ASSESSMENT")
        control["evidence"]["marker"] = "Trial 1"
        (self.root / source["path"]).write_bytes(b"Trial 1 changed")
        self.reject("PPL_STALE")
        source["path"] = str(self.root / "observations.txt")
        self.reject("PPL_PATH")
