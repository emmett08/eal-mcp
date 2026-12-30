"""PPL/1 acceptance and mutations at the boundaries between verification passes."""
from copy import deepcopy
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from core import Problem, fingerprint, load_json, plan_digest, semantics, shape
import main
import sources

ROOT = Path(__file__).resolve().parents[2]
BOARD = ROOT / "examples/ppl/board.ppl"
CONTRACT = BOARD.with_suffix(".requirements.json")


def cli(*args, code=0, env=None):
    result = subprocess.run([sys.executable, "-B", main.__file__, *args], cwd=ROOT,
                            capture_output=True, timeout=60, env=env)
    if result.returncode != code:
        raise AssertionError((args, result.returncode, result.stdout, result.stderr))
    return result


class LanguageTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.raw = BOARD.read_bytes()
        cls.expected = load_json(CONTRACT.read_text(encoding="utf-8"))
        cls.original = main.frontend("parse", cls.raw)
        cls.index = sources.documents(ROOT, cls.expected["documents"], main.frontend)

    def setUp(self):
        self.c, self.plan = deepcopy(self.expected), deepcopy(self.original)
        self.steps = {s["id"]: s for s in self.plan["steps"]}

    def reject(self, code, fn, *args):
        with self.assertRaises(Problem) as caught:
            fn(*args)
        self.assertEqual(caught.exception.issue["code"], "PPL_" + code, caught.exception.issue)
        return caught.exception.issue

    def test_cli_format_and_digest(self):
        digest = cli("digest", CONTRACT).stdout.decode().strip()
        self.assertEqual(digest, self.original["contract"])
        self.assertEqual(digest, fingerprint(self.c))
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "annotated plan.ppl"
            path.write_bytes(b"// Additional heading\n\n" + self.raw)
            output = cli("format", path).stdout
            self.assertNotIn(b"Additional heading", output)
            path.write_bytes(output)
            parsed = json.loads(cli("parse", path).stdout)
            self.assertEqual(plan_digest(parsed), plan_digest(self.plan))
            self.assertEqual(cli("format", path).stdout, output)
        self.steps["opening"]["text"] += " Changed."
        self.assertNotEqual(plan_digest(self.plan), plan_digest(self.original))

    def test_cli_rejects_invalid_inputs(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "bad.ppl"
            for raw in (b"PPL/2 plan", b"\xff", self.raw + b" trailing"):
                with self.subTest(raw=raw[-12:]):
                    path.write_bytes(raw)
                    result = cli("parse", path, code=2)
                    self.assertEqual(result.stdout, b"")
                    error, = json.loads(result.stderr)["issues"]
                    self.assertEqual(error["code"], "PPL_SYNTAX")
                    self.assertRegex(error["message"], r"<stdin>:\d+:\d+")
            path.write_bytes(b"x" * (2**21 + 1))
            self.assertIn(b"PPL_BUDGET", cli("parse", path, code=3).stderr)
            for bad in (b'{"x":1,"x":2}', b'{"x":NaN}'):
                path.write_bytes(bad)
                self.assertIn(b"PPL_JSON", cli("digest", path, code=2).stderr)
        empty = dict(os.environ, PPL_CLASSPATH="")
        self.assertIn(b"PPL_RUNTIME", cli("parse", BOARD, code=3, env=empty).stderr)

    def test_check_and_bidirectional_trace(self):
        report = json.loads(cli("check", BOARD, "--requirements", CONTRACT, "--details").stdout)
        self.assertEqual(report["structure"], "pass")
        self.assertEqual(report["semantic_adequacy"], "unassessed")
        self.assertEqual(report["reader_learning"], "unmeasured")
        self.assertEqual(report["rendered"], "unverified")
        self.assertEqual(set(report["expired"]["widen"]), {"onlyOpen", "offered"})
        self.assertNotIn("offered", report["active"])
        self.assertIn("choice", report["active"])
        trace = report["trace"]
        self.assertEqual(set(trace["sources"]), set(self.index[0]))
        self.assertEqual(set(trace["uses"]), set(self.steps))
        self.assertEqual({(k, ref) for k, refs in trace["uses"].items() for ref in refs},
                         {(k, ref) for ref, uses in trace["sources"].items() for k in uses})
        self.assertEqual({a.split(":")[0] for _, a in trace["anchors"]}, sources.KINDS)

    def test_cli_check_distinguishes_failure_invalid_input_and_unavailability(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "lesson.ppl"
            args = ("check", path, "--requirements", CONTRACT)
            path.write_bytes(self.raw.replace(b"term Action", b"term OtherAction"))
            failed = json.loads(cli(*args, code=1).stdout)
            self.assertEqual(failed["structure"], "fail")
            self.assertEqual(failed["issues"][0]["code"], "PPL_BINDING")
            path.write_bytes(b"PPL/1")
            invalid = json.loads(cli(*args, code=2).stdout)
            self.assertEqual(invalid["issues"][0]["code"], "PPL_SYNTAX")
            path.write_bytes(self.raw)
            empty = dict(os.environ, PPL_CLASSPATH="")
            incomplete = json.loads(cli(*args, code=3, env=empty).stdout)
            self.assertEqual(incomplete["structure"], "incomplete")
            self.assertEqual(incomplete["issues"][0]["code"], "PPL_RUNTIME")

    def test_frozen_inventory(self):
        del self.c["obligations"]["offered"]
        self.reject("DIGEST", shape, self.c, self.plan)
        self.plan["contract"] = fingerprint(self.c)
        self.reject("INVENTORY", shape, self.c, self.plan)
        self.plan["steps"].remove(self.steps["offered"])
        self.reject("UNKNOWN", shape, self.c, self.plan)

    def test_step_shape_and_order(self):
        for name, mutation, error in (
            ("onlyOpen", {"id": "opening"}, "DUPLICATE"),
            ("duty", {"id": "functions"}, "DUPLICATE"),
            ("opening", {"needs": ["unknown"]}, "UNKNOWN"),
            ("opening", {"needs": ["verdict"]}, "ORDER"),
            ("opening", {"scope": "general"}, "FIELDS"),
            ("joint", {"components": ["allowed"]}, "BINDING"),
            ("choice", {"needs": ["same"]}, "NEEDS"),
            ("duty", {"needs": ["opening", "opening"]}, "NEEDS"),
            ("duty", {"unit": "theory"}, "ROLE"),
            ("habit", {"anchors": ["failure:X04"]}, "BINDING"),
            ("checklist", {"warrant": " "}, "TEXT"),
            ("design", {"residual": "-"}, "TEXT"),
            ("verdict", {"sources": ["eto:board.G2"]}, "BINDING"),
        ):
            with self.subTest(step=name, mutation=mutation):
                step = self.steps[name]
                with patch.dict(step, mutation):
                    issue = self.reject(error, shape, self.c, self.plan)
                    self.assertEqual((issue["line"], issue["column"]), (step["line"], step["column"]))
        self.plan["shortcuts"].append(["choice", "necessary"])
        self.reject("SHORTCUT", shape, self.c, self.plan)

    def test_preliminary_units_and_optional_steps(self):
        self.c["before_theory"].append("theory")
        self.plan["contract"] = fingerprint(self.c)
        self.reject("PRELUDE", shape, self.c, self.plan)
        self.c["before_theory"].pop()
        self.c["obligations"]["choice"]["optional"] = True
        self.plan["contract"] = fingerprint(self.c)
        self.reject("OPTIONAL", shape, self.c, self.plan)

    def test_semantic_mutations_after_name_resolution(self):
        graph = shape(self.c, self.plan)
        for name, mutation, error in (
            ("joint", {"term": "Action"}, "TERM"),
            ("joint", {"components": ["action"]}, "COMPONENT"),
            ("allowed", {"needs": ["action", "duty", "finiteSets"]}, "SCOPE"),
            ("necessary", {"needs": ["duty"]}, "SCOPE"),
            ("same", {"needs": ["hypotheses"]}, "PROOF"),
            ("choice", {"needs": ["same"]}, "PROOF"),
            ("equivalent", {"result": "CellNecessity"}, "RESULT"),
            ("verdict", {"needs": ["equivalent"]}, "BARE_STATEMENT"),
            ("verdict", {"needs": ["same", "duty", "paired"]}, "PROOF"),
            ("verdict", {"premises": {"paired": "cited:brief"}}, "PREMISE"),
            ("verdict", {"premises": {"duty": "measured:", "paired": "cited:brief"}}, "BASIS"),
            ("verdict", {"status": "supported"}, "CONDITIONAL"),
            ("compareOld", {"history": ["verdict"]}, "HISTORY"),
            ("widen", {"needs": ["choice"], "withdraw": ["choice"]}, "WITHDRAW"),
            ("receiveBrief", {"scope": "unrestricted"}, "HANDOFF"),
            ("receiveBrief", {"needs": []}, "HANDOFF"),
            ("noCommon", {"finding": "common"}, "ANSWER"),
            ("habit", {"rival": self.steps["habit"]["mechanism"]}, "RISK"),
            ("habit", {"status": "diagnosed"}, "RISK"),
            ("design", {"needs": ["paired"]}, "CONTROL"),
            ("testAnswer", {"needs": ["test", "habit"]}, "OPEN"),
            ("transferCase", {"rubric": {"minimum": "state the bound"}}, "RUBRIC"),
            ("transferCase", {"task": "  " + self.steps["verdict"]["text"].upper()}, "TRANSFER"),
            ("transferCase", {"status": "learned"}, "TRANSFER"),
        ):
            with self.subTest(step=name, mutation=mutation), patch.dict(self.steps[name], mutation):
                self.reject(error, semantics, self.c, graph)
        self.c["questions"]["common"] = "testAnswer"
        self.reject("DISPOSITION", semantics, self.c, graph)
        del self.c["questions"]["common"]
        self.reject("QUESTION", semantics, self.c, graph)

    def test_cannot_hide_local_or_conditional_origins_behind_a_derivation(self):
        graph = shape(self.c, self.plan)
        prior = {"id": "intermediate", "role": "derive", "needs": ["verdict"], "text": "Apply again."}
        later = dict(self.steps["verdict"], id="reuse", status="supported",
                     premises={"duty": "cited:brief", "paired": "measured:table"},
                     needs=["choice", "duty", "paired", "intermediate"])
        graph.steps[-1:-1] = [prior, later]
        self.c["obligations"]["reuse"] = {"premises": ["duty", "paired"]}
        self.reject("CONDITIONAL", semantics, self.c, graph)
        later.update(status="conditional", premises={"duty": "cited:brief"},
                     needs=["choice", "duty", "intermediate"])
        self.c["obligations"]["reuse"]["premises"] = ["duty"]
        self.reject("PREMISE", semantics, self.c, graph)

    def test_final_check_requires_live_dispositions_even_when_conclusion_omits_them(self):
        graph = shape(self.c, self.plan)
        self.steps["close"]["needs"] = ["choice"]
        graph.steps.insert(-1, {"id": "retire", "role": "revise", "needs": ["verdict"],
                                "withdraw": ["verdict"]})
        plain = main.routes.analyse(*graph.args())
        self.assertFalse(plain["issues"])
        result = main.routes.analyse(*main.final_checks(graph, self.c))
        self.assertTrue(all(i["code"] == "PPL_ROUTE_NEED" and i["step"] == "close"
                            for i in result["issues"]))
        messages = str(result["issues"])
        for name in ["noCommon", "testAnswer", "transferCase"]:
            self.assertIn(name, messages)

    def test_required_exercise_or_explicit_limit_can_dispose_of_a_question(self):
        graph = shape(self.c, self.plan)
        end = self.steps["testAnswer"]
        del end["question"], end["finding"]
        for role, fields in (("exercise", {"criterion": "Identify the two conflicting commands."}),
                             ("limit", {"impact": "No decision", "reopening": "Obtain both rows."})):
            with self.subTest(role=role), patch.dict(end, role=role, **fields):
                self.assertEqual(semantics(self.c, graph)["questions"]["test"], "testAnswer")
                if role == "exercise":
                    graph.optional.add("testAnswer")
                    self.reject("DISPOSITION", semantics, self.c, graph)
                    graph.optional.remove("testAnswer")

    def test_source_mutations_after_semantic_checks(self):
        graph = shape(self.c, self.plan)
        symbols = semantics(self.c, graph)
        for name, mutation, error in (
            ("opening", {"sources": ["eto:board.C99"]}, "SOURCE"),
            ("habit", {"anchors": ["bias:H03.06", "failure:X04"]}, "ANCHOR"),
            ("habit", {"anchors": ["failure:X10"]}, "ANCHOR"),
            ("common", {"anchors": ["question:board.Test"]}, "ANCHOR"),
            ("noCommon", {"needs": ["common"]}, "ANCHOR"),
            ("noCommon", {"question": "test"}, "ANCHOR"),
            ("equivalent", {"sources": ["math:board.CellChoice", "eto:rules.C1"]}, "EJL"),
            ("choice", {"sources": ["eto:rules.W1"]}, "MATH"),
        ):
            with self.subTest(step=name, mutation=mutation), patch.dict(self.steps[name], mutation):
                self.reject(error, sources.resolve, graph, symbols, self.index)
        index, _, results = self.index
        for key, value, error in (
            ("ejl:rules.Choice", ["rules.C2"], "EJL"),
            ("brief:board.Other", "Unmapped observation", "COVERAGE"),
            ("eto:board.C2", ["stage:board.Verify"], "ANCHOR"),
        ):
            with self.subTest(key=key), patch.dict(index, {key: value}):
                self.reject(error, sources.resolve, graph, symbols, self.index)
        with patch.dict(results, {"CellChoice": ("math:board.CellChoice", ["missingLemma"])}):
            self.reject("MATH", sources.resolve, graph, symbols, self.index)
        for name in ("equivalent", "choice"):
            self.steps[name]["needs"].remove("same")
        self.reject("MATH", sources.resolve, graph, symbols, self.index)

    def test_companion_location_and_digest(self):
        def write(path, raw):
            path.write_bytes(raw)
            return {"path": path.name, "sha256": sha256(raw).hexdigest()}

        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            text = root / "proof.tex"
            locator = {"file": write(text, b"Proof A\nProof B\n"), "marker": "Proof A"}
            result = {"statement": "A", "proof": "See Proof A", "requires": [], "companion": locator}

            def load():
                spec = write(root / "proof.json", json.dumps({"A": result}).encode())
                return sources.documents(root, {"math:case": spec}, main.frontend)

            self.assertIn("math:case.A", load()[0])
            for marker in ["Proof", "Proof C", " "]:
                locator["marker"] = marker
                self.reject("MATH", load)
            locator["marker"] = "Proof A"
            text.write_bytes(b"Proof A\nAn edit.\n")
            self.reject("STALE", load)
            locator["file"]["path"] = str(text)
            self.reject("PATH", load)
            locator["file"]["path"] = str(BOARD)
            self.reject("PATH", load)

    def test_no_pass_on_inconclusive_or_contradictory_solver(self):
        with patch.object(main, "frontend", return_value=self.plan), \
             patch.object(sources, "documents", return_value=self.index):
            for status, code in (("unknown", "PPL_SOLVER"), ("unavailable", "PPL_SOLVER"),
                                 ("sat", "PPL_DISAGREEMENT")):
                with self.subTest(status=status), patch.object(main.routes, "solve", return_value={"status": status}):
                    report = main.verify(self.raw, self.c, ROOT, z3=True)
                    self.assertEqual(report["structure"], "incomplete")
                    self.assertEqual(report["issues"][0]["code"], code)
            self.plan["shortcuts"].append(["opening", "choice"])
            report = main.verify(self.raw, self.c, ROOT)
            self.assertEqual(report["structure"], "fail")
            self.assertIn("PPL_ROUTE_SKIPPED", {x["code"] for x in report["issues"]})
