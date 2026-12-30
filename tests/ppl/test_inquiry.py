"""Cross-chapter questions, live alternative supports and assessment evidence."""
from copy import deepcopy
from hashlib import sha256
from itertools import combinations
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from core import Problem, fingerprint
import inquiry
import main
import manuscript
import planner


ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "examples/ppl/investigation.ppl"
BOOK = SOURCE.read_bytes()
CONTRACT = json.loads(SOURCE.with_suffix(".requirements.json").read_bytes())
DATA = json.loads(SOURCE.with_name("inquiry.json").read_bytes())


class InquiryTests(unittest.TestCase):
    def test_front_end(self):
        book = main.frontend("parse", BOOK)
        self.assertEqual(book["contract"], fingerprint(CONTRACT))
        self.assertEqual(book["inquiry"], CONTRACT["inquiry"]["sha256"])
        self.assertEqual(main.frontend("format", BOOK).encode(), BOOK)
        decl = BOOK.splitlines()[1]
        for text in (BOOK.replace(decl, decl + b" " + decl), BOOK.replace(decl, b'inquiry "path";'),
                     BOOK.replace(decl, b"inquiry ref;")):
            with self.assertRaises(Problem):
                main.frontend("parse", text)
        # The extension must not reserve a previously legal chapter name.
        old = BOOK.replace(decl, b"").replace(b"Primer", b"inquiry")
        result = main.frontend("parse", old)
        self.assertNotIn("inquiry", result)
        self.assertEqual(result["chapters"][0], "inquiry")
        self.assertEqual(main.verify(old, CONTRACT, ROOT)["issues"][0]["code"], "PPL_CONTRACT")

    def test_external_pin(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            path = root / "q.json"
            path.write_bytes(b'{"format":"PPL-inquiry/1", "questions":{}, "capabilities":{}}')
            digest = sha256(path.read_bytes()).hexdigest()
            c = {"inquiry": {"path": path.name, "sha256": digest}}
            self.assertEqual(inquiry.load({"inquiry": digest}, c, root)["format"], "PPL-inquiry/1")
            with self.assertRaisesRegex(Problem, "declaration"):
                inquiry.load({"inquiry": "0" * 64}, c, root)
            path.write_bytes(path.read_bytes() + b"\n")
            with self.assertRaisesRegex(Problem, "changed"):
                inquiry.load({"inquiry": digest}, c, root)

    def test_alternatives_exhaustive(self):
        # Compare the compressed test with explicit enumeration of every
        # shortcut graph on five vertices. Some paths skip the use itself.
        edges = [(a, b) for a in range(5) for b in range(a + 2, 5)]
        bundles = [set(t) for n in (1, 2) for t in combinations(range(4), n)]
        for mask in range(1 << len(edges)):
            jumps = {i: [] for i in range(5)}
            for i, (a, b) in enumerate(edges):
                if mask & (1 << i):
                    jumps[a].append(b)
            paths = [[{0}], [], [], [], []]
            for i in range(4):
                for n in jumps[i] + [i + 1]:
                    paths[n].extend(path | {n} for path in paths[i])
            for target in (3, 4):
                for x, y in combinations(bundles, 2):
                    if max(x | y) >= target:
                        continue
                    expected = all(x <= path or y <= path for path in paths[target])
                    self.assertEqual(inquiry._covered(target, [x, y], sorted(jumps.items())), expected)


class CourseTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if planner.solve(["x"], set(), {}, [])["status"] == "unavailable":
            raise unittest.SkipTest("Z3 is needed for manuscript validation")
        cls.chapters = {k: manuscript._chapter(k, CONTRACT["chapters"][k], ROOT,
                                               main.frontend, main.final_checks, None, False)
                        for k in CONTRACT["order"]}

    def setUp(self):
        self.data = deepcopy(DATA)
        self.graph = deepcopy(self.chapters)
        self.q = self.data["questions"]
        self.c = self.data["capabilities"]

    def fails(self, code):
        with self.assertRaises(Problem) as exc:
            inquiry.Inquiry(self.data, self.graph)
        self.assertEqual(exc.exception.issue["code"], "PPL_" + code)

    def test_manuscript_replay(self):
        report = main.verify(BOOK, CONTRACT, ROOT, details=True)
        self.assertEqual(report["structure"], "pass", report["issues"])
        self.assertEqual(report["inquiry"]["questions"], 3)
        self.assertEqual(report["inquiry"]["capabilities"], 2)
        self.assertEqual(report["reader_learning"], "unmeasured")
        self.assertEqual(report["semantic_adequacy"], "unassessed")
        for route in report["routes"].values():
            self.assertEqual(route["capabilities"], "covered")
        # In the written sequence the proof precedes these observations.
        # On the example-first route the observations precede that proof.
        self.c["Distinguish"].update(uses=["Board.paired"], bundles=[["Board.choice"]])
        review = inquiry.Inquiry(self.data, self.graph)
        review.check_order(report["routes"]["proofFirst"]["order"])
        with self.assertRaisesRegex(Problem, "Board.paired"):
            review.check_order(report["routes"]["tryFirst"]["order"])

    def test_missing_or_false_answer_link(self):
        deleted = self.q.pop("Board.test")
        self.fails("INQUIRY_COVERAGE")
        self.q["Board.test"] = deleted
        self.q["Board.common"]["findings"] = ["Board.paired"]
        self.fails("INQUIRY_FINDING")
        self.q["Board.common"]["findings"] = ["Board.verdict", "Primer.choice"]
        self.fails("INQUIRY_FINDING")
        self.q["Board.common"]["findings"] = ["Board.verdict"]
        self.q["Board.common"]["disposition"] = "Board.testAnswer"
        self.fails("INQUIRY_QUESTION")

    def test_deferred_question_has_real_consumer(self):
        item = self.q["Primer.rate"]
        item.update(status="deferred")
        self.fails("INQUIRY_HANDOFF")
        link = dict(scope=item["scope"], purpose="Use an exhaustive list for each board.",
                    **{"from": "Primer.choice", "to": "Board.checklist"})
        item["handoffs"] = [link]
        self.fails("INQUIRY_RECEIVER")
        consumer = self.graph["Board"]["by"]["checklist"]
        consumer["text"] += " Primer.choice. " + item["scope"]
        summary = inquiry.Inquiry(self.data, self.graph).summary
        self.assertEqual(summary["handoffs"][0]["to"], "Board.checklist")
        link["to"] = "Primer.finish"
        self.fails("INQUIRY_HANDOFF")
        link["to"] = "Board.reminder"
        self.fails("INQUIRY_HANDOFF")
        link["to"] = "Board.transferCase"
        self.fails("INQUIRY_RECEIVER")
        link["scope"] = "All devices"
        self.fails("INQUIRY_SCOPE")

    def test_assessment_coverage_and_other_capabilities(self):
        record = self.c.pop("Selection")
        self.fails("ASSESSMENT_COVERAGE")
        self.c["New"] = record
        self.c["Other"] = dict(record, ability="Check every constraint separately.")
        self.assertEqual(inquiry.Inquiry(self.data, self.graph).summary["capabilities"], 3)
        self.c["Other"]["rival"] = self.c["Other"]["rebuttal"]
        self.fails("ASSESSMENT")
        del self.c["Other"]["warrant"]
        self.fails("ASSESSMENT")

    def test_transitive_expiry_and_skipped_reminder(self):
        claim = self.c["Distinguish"]
        claim["bundles"] = [["Board.offered", "Board.choice"]]
        self.fails("CAPABILITY_ROUTE")
        claim["bundles"] = [["Board.reminder"]]
        self.fails("CAPABILITY_ROUTE")
        claim["bundles"].append(["Board.verdict", "Board.choice"])
        inquiry.Inquiry(self.data, self.graph)
        claim["bundles"] = [["Board.equivalent"]]
        self.fails("BUNDLE")
        claim["bundles"] = [["Board.verdict"]]
        claim["uses"] = ["Primer.chosen"]
        self.fails("CAPABILITY_ROUTE")

    def test_open_basis_and_malformed_records(self):
        item = self.q["Primer.rate"]
        item["basis"] = "open"
        self.fails("INQUIRY_STATUS")
        item["basis"] = []
        self.fails("INQUIRY_QUESTION")
        item["basis"] = "measurement"
        item["findings"] = [["Primer.choice"]]
        self.fails("INQUIRY_FINDING")

