"""Regressions for the exact sentence selected and the text a renderer returns."""
import unittest
from eal_editor import repair


class BoundaryTests(unittest.TestCase):
    def test_fragment_and_truncated_number(self):
        sentence = "If no test is possible, the buyer must wait."
        for source, target in [(sentence, "the buyer must wait."),
                               (r"\negate{claim}The buyer must wait.", "The buyer must wait."),
                               ("The meter displays 3.5 V.", "The meter displays 3."),
                               ("Dr Smith reports a fault.", "Dr."),
                               ("Dr Smith reports a fault.", "Smith reports a fault."),
                               ("The test failed. Another reason.", "est failed.")]:
            with self.subTest(target=target), self.assertRaises(ValueError):
                repair.request("S", source, target, "RE012", "inference")

    def test_retain_complete_consecutive_sentences(self):
        target = "The meter displays 3.5 V. The operator reads it."
        source = "The power is 6 W. " + target + " The engineer compares the values."
        self.assertEqual(repair.request("S", source, target, "RE012", "inference")["target"], target)

    def test_renderer_cannot_rewrite_or_relabel(self):
        target = "A report proves that a connection exists."
        req = repair.request("S", target, target, "RS045", "report")
        p = dict(request_sha256=repair.digest(req), proposer="writer", mode="teach",
                 note_key="RS045_TeachTest", diagnosis="The witness may have misidentified the terminals.",
                 correction="The technician reports a connection between the terminals.",
                 status="report", reason="The technician has made only a report.")
        review = dict(proposal_sha256=repair.digest(p), reviewer="proofreader", approved=True,
                      reason="This preserves the status of testimony.")
        def submit(prefix="", command="nt", gap=" "):
            def render(text, candidate):
                return (prefix + "“" + text + "”" + "\\" + command + "{" + candidate["note_key"]
                        + "}" + gap + candidate["correction"])
            return repair.apply(req, p, review, lambda t: ["RS045"] if "proves" in t else [], render=render)
        self.assertIn(r"\nt{RS045_TeachTest}", submit())
        for invalid in (dict(command="label"), dict(command="ref"), dict(prefix="New premise. "),
                        dict(gap="\n\n"), dict(gap=" A different sentence. ")):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                submit(**invalid)
