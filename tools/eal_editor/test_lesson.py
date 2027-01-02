import unittest
from copy import deepcopy
from eal_editor import lesson, repair


class LessonTest(unittest.TestCase):
    def setUp(self):
        text = "Either installation can produce the readings."
        self.req = repair.request("Q7", text, text, "RE012", "inference")
        self.p = dict(mode="teach", request_sha256=repair.digest(self.req), proposer="editor",
                      note_key="RE012_Teach", status="inference",
                      diagnosis="The word ‘either’ could mean at least one installation.",
                      correction="Both installations can produce the readings. The buyer cannot distinguish them.",
                      reason="A single possible installation would be distinguishable.")
        self.link = dict(code="RE012", cue="either", reading="at least one", replacement="both installations",
                         consequence="cannot distinguish", diagnosis=lesson.sentences(self.p["diagnosis"]),
                         correction=lesson.sentences(self.p["correction"]),
                         warrant="A common observation cannot distinguish the two installations.")
        self.logic = dict(expected="and(A,B)", actual="and(B,A)", defective="or(A,B)",
                          meaning="Each atom asserts the possibility for one installation.")

    def test_agreement(self):
        lesson.verify(self.req, self.p, self.link, self.logic)
        lesson.verify(self.req, self.p, self.link)

    def test_independent_span_alignment(self):
        for key, value in (("code", "RE063"), ("reading", "any voltage"), ("cue", "test"),
                           ("consequence", "can distinguish"), ("replacement", "cannot distinguish")):
            with self.subTest(key=key), self.assertRaises(ValueError):
                lesson.verify(self.req, self.p, dict(self.link, **{key: value}))
        for key in ("correction", "diagnosis"):
            with self.subTest(key=key), self.assertRaises(ValueError):
                lesson.verify(self.req, dict(self.p, **{key: "An unrelated claim now intervenes. " + self.p[key]}),
                              self.link)

    def test_missing_contrast_or_changed_assumption(self):
        for key, value in (("defective", "and(B,A)"), ("actual", "or(A,B)"),
                           ("actual_assumptions", ["B"]), ("assumptions", ["A", "not(A)"])):
            with self.subTest(key=key), self.assertRaises(ValueError):
                contract = deepcopy(self.logic)
                contract[key] = value
                lesson.verify(self.req, self.p, self.link, contract)
