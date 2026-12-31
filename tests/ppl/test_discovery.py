"""Mutations of independent source, crosswalk and candidate inventories."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import tempfile
import unittest

from core import Problem
import discovery
import main


ROOT = Path(__file__).resolve().parents[2]
BOARD = ROOT / "examples/ppl/board.ppl"


class DiscoveryTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.spec = json.loads(BOARD.with_suffix(".discovery.json").read_text(encoding="utf-8"))
        cls.contract = json.loads(BOARD.with_suffix(".requirements.json").read_text(encoding="utf-8"))
        cls.steps = main.frontend("parse", BOARD.read_bytes())["steps"]
        cls.found = discovery.discover(ROOT, cls.spec, main.frontend)

    def test_inventory_precedes_the_plan(self):
        spec = {"format": self.spec["format"], "documents": {"math:board": self.spec["documents"]["math:board"]},
                "tex": deepcopy(self.spec["tex"])}
        spec["tex"]["rules"]["bindings"].clear()
        found = discovery.discover(ROOT, spec, None)
        self.assertEqual(set(found["math"]), {"CellNecessity", "CellChoice"})
        self.assertEqual(len(found["blocks"]), 6)
        self.assertEqual(found["blocks"]["rules.assumption.1"]["labels"], [])
        self.assertEqual(found["blocks"]["rules.proof.2"]["follows"], "rules.theorem.1")
        report = discovery.check(self.found, self.steps, self.contract)
        self.assertEqual(report["sites"], 21)
        self.assertEqual(report["kinds"], {"lemma": 1, "theorem": 1})
        self.assertEqual(report["locations"]["necessary"]["labels"], ["CellNecessity"])

    def test_matching_omissions_do_not_pass(self):
        contract, steps = deepcopy(self.contract), deepcopy(self.steps)
        del contract["documents"]["brief:board"]
        for x in list(contract["obligations"].values()) + steps:
            x["sources"] = [r for r in x["sources"] if not r.startswith("brief:")]
        with self.assertRaisesRegex(Problem, "source files"):
            discovery.check(self.found, steps, contract)
        contract, steps = deepcopy(self.contract), deepcopy(self.steps)
        del contract["obligations"]["allowed"]
        steps = [x for x in steps if x["id"] != "allowed"]
        with self.assertRaisesRegex(Problem, "define"):
            discovery.check(self.found, steps, contract)

    def test_missing_source_teaching_and_anchors(self):
        for name, field, value in [
                ("opening", "sources", ["brief:board.Setup", "eto:board.C1"]),
                ("verdict", "sources", ["math:board.CellChoice"])]:
            steps = deepcopy(self.steps)
            step = next(s for s in steps if s["id"] == name)
            step[field] = value
            if name == "opening":
                step.pop("anchors")
            with self.assertRaises(Problem):
                discovery.check(self.found, steps, self.contract)

    def test_crosswalk_must_cover_distinct_typed_events(self):
        for mutation in (
            lambda d: d["results"].pop("CellChoice"),
            lambda d: d["definitions"].update(joint="Cell"),
            lambda d: d["assumptions"].pop("onlyOpen"),
            lambda d: d["results"]["CellChoice"].update(kind="corollary"),
            lambda d: d["results"]["CellChoice"].update(proof="same"),
            lambda d: d["bindings"].pop("rules.assumption.1"),
            lambda d: d["bindings"].update({"rules.theorem.1": "necessary"}),
            lambda d: d["bindings"].update({"rules.proof.1": "choice", "rules.proof.2": "same"}),
            lambda d: d["bindings"].update({"rules.definition.1": "onlyOpen"}),
        ):
            found = deepcopy(self.found)
            mutation(found)
            with self.subTest(mutation=mutation), self.assertRaises(Problem):
                discovery.check(found, self.steps, self.contract)

    def test_tex_comment_literal_and_unnumbered_blocks(self):
        text = r"""% \begin{definition}Missing end in a comment.
\begin{verbatim}
\begin{lemma}
\end{verbatim}
\verb|\begin{assumption}|
\begin{comment}\begin{proof}\end{comment}
\% \begin{corollary*} C \label{Cor} \end{corollary*} % prose
\begin{proof} QED. \end{proof}
"""
        blocks = dict(discovery._blocks(text, "units"))
        self.assertEqual(list(blocks), ["corollary.1", "proof.1"])
        self.assertEqual(blocks["corollary.1"]["line"], 7)
        self.assertEqual(blocks["proof.1"]["follows"], "units.corollary.1")
        for invalid in [r"\begin{proof}", r"\end{corollary}", r"\begin{lemma}\end{lemma*}",
                        r"\begin{theorem}\begin{definition}", r"\verb|", r"\begin{comment}"]:
            with self.subTest(source=invalid), self.assertRaises(Problem):
                list(discovery._blocks(invalid, "invalid"))

    def test_unclassified_companion_and_changed_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)

            def write(name, contents):
                raw = contents.encode()
                (root / name).write_bytes(raw)
                return {"path": name, "sha256": sha256(raw).hexdigest()}

            file = write("lesson.tex", r"\begin{lemma}\label{X}Rule\end{lemma}")
            result = {"statement": "Rule", "proof": "Proof", "requires": [],
                      "companion": {"file": file, "marker": r"\label{X}"}}
            docs = {"math:x": write("x.json", json.dumps({"X": result}))}
            spec = {"format": "PPL-discovery/1", "documents": docs}
            self.assertEqual(discovery.discover(root, spec, None)["unscanned"], ["lesson.tex"])
            shared = dict(spec, shared_tex={"lesson.tex": "first"})
            scans = {"first": {"lesson.tex": file["sha256"]}}
            earlier = discovery.discover(root, shared, None, prior_scans=scans)
            self.assertEqual(earlier["unscanned"], [])
            self.assertEqual(earlier["math"], {"X": "math:x.X"})
            for invalid in (None, {"second": scans["first"]}, {"first": {"lesson.tex": "0"*64}},
                            {"first": {"other.tex": file["sha256"]}}):
                with self.subTest(prior=invalid), self.assertRaisesRegex(Problem, "full scan"):
                    discovery.discover(root, shared, None, prior_scans=invalid)
            spec["tex"] = {"x": {"file": file, "bindings": {}}}
            self.assertEqual(discovery.discover(root, spec, None)["unscanned"], [])
            with self.assertRaisesRegex(Problem, "full scan"):
                discovery.discover(root, dict(shared, tex=spec["tex"]), None, prior_scans=scans)
            write("lesson.tex", "replacement")
            with self.assertRaisesRegex(Problem, "changed"):
                discovery.discover(root, shared, None, prior_scans=scans)
            with self.assertRaisesRegex(Problem, "changed"):
                discovery.discover(root, spec, None)

    def test_eto_definition_must_teach_a_term(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            path = root / "x.eto"
            path.write_bytes("C₁ Read the dial.\n    D₁ A scale is an ordered set of marks (def:x.Scale).\n".encode())
            docs = {"eto:x": {"path": path.name, "sha256": sha256(path.read_bytes()).hexdigest()}}
            spec = {"format": "PPL-discovery/1", "documents": docs}
            found = discovery.discover(root, spec, main.frontend)
            steps = [{"id": "mention", "role": "recall", "sources": ["eto:x.C1", "eto:x.D1"]}]
            with self.assertRaisesRegex(Problem, "define"):
                discovery.check(found, steps, {"documents": docs, "obligations": {}})
