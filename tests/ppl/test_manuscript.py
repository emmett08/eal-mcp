"""Exercise composition, reader preparation and synthesis at the language boundary."""
from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys
import unittest
from unittest.mock import patch

from core import Problem, fingerprint
import main
import manuscript
import planner
import progression


ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "examples/ppl/controller.ppl"
CONTRACT = SOURCE.with_suffix(".requirements.json")


class ManuscriptTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.text = SOURCE.read_bytes()
        cls.book = main.frontend("parse", cls.text)
        cls.contract = json.loads(CONTRACT.read_bytes())

    def test_grammar(self):
        formatted = main.frontend("format", b"// edition\n" + self.text)
        self.assertEqual(formatted.encode(), self.text)
        self.assertEqual(main.frontend("parse", formatted.encode()), self.book)
        self.assertEqual(self.book["contract"], fingerprint(self.contract))
        for before, after in (
            ("chapter Board;", "chapter Board; chapter Board;"),
            ("profile Technician", "profile Experienced"),
            ("knows [tables]", "knows [tables, tables]"),
            ("route prepare", "route tryFirst"),
            ("from Primer.sets;", "from Primer.sets; supply Board.finiteSets from Primer.sets;"),
            ("Board.finiteSets", "finiteSets"),
            ("theory-first", "unsupported"), ("PPL/1", "PPL/2"),
        ):
            with self.subTest(after=after), self.assertRaises(Problem):
                main.frontend("parse", self.text.replace(before.encode(), after.encode()))

    def test_independent_contract(self):
        for before, after, code in (
            ("chapter Board;", "", "PPL_CHAPTER"),
            ("knows [tables]", "knows [functions]", "PPL_PROFILE"),
            ("theory-first", "example-first", "PPL_PROFILE"),
        ):
            with self.subTest(before=before):
                out = main.verify(self.text.replace(before.encode(), after.encode()), self.contract, ROOT)
                self.assertEqual(out["issues"][0]["code"], code)
        bad = deepcopy(self.contract)
        bad["lessons"]["quick"]["minutes"] = True
        with self.assertRaisesRegex(Problem, "Invalid prerequisite"):
            progression.knowledge(bad, self.book)
        self.assertEqual(main.verify(self.text, bad, ROOT)["issues"][0]["code"], "PPL_DIGEST")

    def test_discover_without_chapter(self):
        path = SOURCE.with_name("board.discovery.json")
        report = subprocess.run([sys.executable, "-B", main.__file__, "discover", path], cwd=ROOT,
                                capture_output=True, check=True, timeout=60)
        data = json.loads(report.stdout)
        self.assertIn("eto:board.G1", data["sites"])
        self.assertEqual(data["blocks"]["rules.lemma.1"]["labels"], ["CellNecessity"])

    def test_incomplete_verification(self):
        with patch.object(manuscript.routes, "solve", return_value={"status": "unavailable"}):
            out = main.verify(self.text, self.contract, ROOT)
            self.assertEqual(out["structure"], "incomplete")
            self.assertEqual(out["issues"][0]["code"], "PPL_SOLVER")


class RouteTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.book = main.frontend("parse", SOURCE.read_bytes())
        cls.contract = json.loads(CONTRACT.read_bytes())
        if planner.solve(["x"], set(), {}, [])["status"] == "unavailable":
            raise unittest.SkipTest("Z3 needed for cross-chapter route tests")
        cls.chapters = {k: manuscript._chapter(k, cls.contract["chapters"][k], ROOT,
                                               main.frontend, main.final_checks, None, False)
                        for k in cls.book["chapters"]}

    def test_cli_orders_and_minimum(self):
        run = subprocess.run([sys.executable, "-B", main.__file__, "synthesise", SOURCE,
                              "--requirements", CONTRACT], cwd=ROOT, capture_output=True, timeout=90)
        self.assertEqual(run.returncode, 0, run.stdout[-1024:])
        report = json.loads(run.stdout)
        self.assertEqual(report["structure"], "pass")
        self.assertEqual(report["reader_learning"], "unmeasured")
        self.assertEqual(report["imports"], {"Board.finiteSets": "Primer.sets"})
        routes = report["routes"]
        self.assertEqual(set(routes), set(self.book["routes"]))
        for route in routes.values():
            self.assertEqual(route["lower_bound"], "unsat")
            self.assertEqual(route["omitted"], ["Board.reminder"])
            position = route["order"].index
            self.assertLess(position("Primer.finish"), position("Board.opening"))
            self.assertLess(position("Board.choice"), position("Board.verdict"))
            self.assertLess(position("Board.offered"), position("Board.widen"))
            self.assertLess(position("Board.widen"), position("Board.compareOld"))
        first = routes["tryFirst"]["order"].index
        second = routes["proofFirst"]["order"].index
        self.assertLess(first("Board.paired"), first("Board.action"))
        self.assertLess(second("Board.choice"), second("Board.paired"))
        repair = routes["prepare"]
        self.assertEqual(repair["included"], ["@mapping"])
        self.assertEqual((repair["minutes"], repair["repetition"]), (6, 0))
        self.assertEqual(repair["order"][0], "@mapping")

    def test_graph_defects(self):
        for mode, code in (("missing", "PPL_IMPORT"), ("unbound", "PPL_SUPPLY"),
                           ("expired", "PPL_IMPORT"), ("cycle", "PPL_CYCLE"),
                           ("later", "PPL_ORDER"), ("role", "PPL_EXPORT")):
            c, book, chapters = deepcopy((self.contract, self.book, self.chapters))
            if mode == "cycle":
                chapters["Primer"]["graph"].imports.add("x")
                c["chapters"]["Primer"]["imports"]["x"] = "Board.action"
                book["supplies"]["Primer.x"] = "Board.action"
            elif mode == "later":
                book["chapters"].reverse()
            elif mode == "unbound":
                book["supplies"].clear()
            elif mode == "expired":
                chapters["Primer"]["active"].remove("sets")
            else:
                target = "Primer.unknown" if mode == "missing" else "Primer.formats"
                c["chapters"]["Board"]["imports"]["finiteSets"] = target
            with self.subTest(mode=mode), self.assertRaises(Problem) as exc:
                progression.dependencies(book, c, chapters)
            self.assertEqual(exc.exception.issue["code"], code)

    def test_no_accessible_preparation(self):
        entry, _ = progression.dependencies(self.book, self.contract, self.chapters)
        no_lessons = dict(self.contract, lessons={})
        for style in ("example-first", "remediation"):
            with self.assertRaises(Problem) as exc:
                progression.schedule(self.chapters, no_lessons, entry, [], style, planner.solve)
            self.assertEqual(exc.exception.issue["code"], "PPL_KNOWLEDGE")

    def test_preparation_respects_entry_and_repetition(self):
        entry, _ = progression.dependencies(self.book, self.contract, self.chapters)
        result = progression.schedule(self.chapters, self.contract, entry, [], "remediation", planner.solve)
        self.assertEqual(result["included"], ["@extended"])
        with self.assertRaisesRegex(Problem, "violates precedence"):
            def forged(nodes, edges, costs, groups):
                return {"status": "optimal", "order": list(reversed(nodes)), "included": list(costs)}
            progression.schedule(self.chapters, self.contract, entry, [], "remediation", forged)

    def test_impossible_preview_and_interleaving(self):
        chapters = deepcopy(self.chapters)
        chapters["Board"]["preview"] = ["offered"]
        with self.assertRaisesRegex(Problem, "preclude theory-first"):
            progression.schedule(chapters, self.contract, {}, [], "theory-first", planner.solve)
        with self.assertRaisesRegex(Problem, "Interleaved"):
            progression.replay(chapters, ["Primer.request", "Board.opening", "Primer.sets"])

    def test_no_pass_on_timeout(self):
        with self.assertRaises(Problem) as exc:
            progression.schedule(self.chapters, self.contract, {}, [], "remediation",
                                 lambda *args: {"status": "unknown"})
        self.assertEqual(exc.exception.issue["code"], "PPL_SOLVER")
