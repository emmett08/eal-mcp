"""Synthesis checks against direct enumeration of small reading orders."""
from hashlib import sha256
from itertools import permutations, product
import subprocess
import unittest
from unittest.mock import patch

import planner
import routes


def enumerate_best(nodes, edges, optional, cover):
    """Enumerate every possible ordered subset, retaining all minimisers."""
    best, winners = None, set()
    for size in range(len(nodes) + 1):
        for path in permutations(nodes, size):
            if any(x not in path and x not in optional for x in nodes):
                continue
            if any(not any(x in path for x in group) for group in cover):
                continue
            if any(a in path and b in path and path.index(a) >= path.index(b)
                   for a, b in edges):
                continue
            extra = [x for x in path if x in optional]
            score = (sum(optional[x] for x in extra), len(extra))
            if best is None or score < best:
                best, winners = score, set()
            if score == best:
                winners.add(path)
    return best, winners


class PlannerBoundaryTests(unittest.TestCase):
    def test_reject_malformed_graph_before_solving(self):
        with patch.object(routes, "_query") as query:
            for args in [([], set(), {}, []), (["a", "a"], set(), {}, []),
                         (["a"], {("b", "a")}, {}, []), (["a"], set(), {"x": 5}, []),
                         (["a"], set(), {}, [{"not-in-plan"}]),
                         (["a"], set(), {"a": -1}, []), (["a"], set(), {"a": True}, []),
                         (["a"], set(), {"a": 10**9 + 1}, []),
                         ([str(i) for i in range(8193)], set(), {}, [])]:
                self.assertEqual(planner.solve(*args)["status"], "unknown")
            for timeout in (0, True, -1, float("nan"), 2**32):
                self.assertEqual(planner.solve(["a"], set(), {}, [], timeout_ms=timeout)["status"],
                                 "unknown")
            query.assert_not_called()

    def test_unsat_bound_and_generated_names_only(self):
        malicious = 'invalid)\n(exit)\n;'
        witness = "sat\n((v1 true) (v0 true))"
        with patch.object(routes, "_query", side_effect=[witness, "unsat"]) as query:
            result = planner.solve([malicious, "task"], {(malicious, "task")}, {}, [])
        self.assertEqual(result["order"], [malicious, "task"])
        self.assertEqual(result["lower_bound"], "unsat")
        script, symbols, _ = query.call_args.args
        self.assertNotIn("(exit)", script + symbols)
        self.assertIn("(assert (< cost 0))", script)
        self.assertEqual(result["sha256"], sha256(script.encode()).hexdigest())

    def test_fail_closed_on_bad_proof_or_witness(self):
        witness = "sat\n((v0 true) (v1 true))"
        for response in ["unknown", "unsat\n(error)", "sat", "sat\n((v0 true))",
                         "sat\n((v0 true) (v1 false))", "sat\n((v0 false) (v1 true))",
                         "sat\n((v0 true) (v0 false))", witness + "\n(error)"]:
            with patch.object(routes, "_query", return_value=response):
                result = planner.solve(["x", "y"], set(), {"y": 2}, [{"y"}])
                self.assertEqual(result["status"], "unknown")
        with patch.object(routes, "_query", return_value=witness):
            cyclic = planner.solve(["x", "y"], {("x", "y"), ("y", "x")}, {}, [])
            self.assertEqual(cyclic["status"], "unknown")
        for failure in ["unknown", witness, subprocess.TimeoutExpired("/private", 10)]:
            with patch.object(routes, "_query", side_effect=[witness, failure]):
                result = planner.solve(["x", "y"], set(), {"x": 3}, [])
                self.assertEqual(result["status"], "unknown")
                self.assertNotIn("order", result)
                self.assertNotIn("/private", str(result))
        with patch.object(routes, "_query", return_value="unavailable"):
            self.assertEqual(planner.solve(["x"], set(), {}, [])["status"], "unavailable")


class Z3PlannerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        result = planner.solve(["a"], set(), {}, [])
        if result["status"] == "unavailable":
            raise unittest.SkipTest("Z3 unavailable. Synthesis verification is outstanding.")
        if result["status"] != "optimal":
            raise AssertionError(result)

    def compare(self, nodes, edges, optional, cover):
        best, paths = enumerate_best(nodes, edges, optional, cover)
        result = planner.solve(nodes, edges, optional, cover)
        if not paths:
            self.assertEqual(result["status"], "infeasible")
            self.assertNotIn("order", result)
            return
        self.assertEqual(result["status"], "optimal", result)
        self.assertEqual(result["lower_bound"], "unsat")
        self.assertIn(tuple(result["order"]), paths)
        self.assertEqual((result["cost"], len(result["included"])), best)

    def test_subsets_and_orders_against_exhaustive_oracle(self):
        nodes = ["end", "sets", "algebra", "both"]
        choices = [("sets", "end"), ("algebra", "end"), ("both", "end"),
                   ("end", "both"), ("sets", "algebra"), ("algebra", "sets")]
        for mask in product([False, True], repeat=len(choices)):
            with self.subTest(mask=mask):
                edges = {edge for edge, chosen in zip(choices, mask) if chosen}
                self.compare(nodes, edges, {"sets": 1, "algebra": 2, "both": 4},
                             [{"sets", "both"}, {"algebra", "both"}])

    def test_coverage_and_ties(self):
        nodes = ["test", "practice", "sets", "proof"]
        edges = {("practice", "test"), ("proof", "test"), ("sets", "test")}
        for costs in [(1, 1, 2), (0, 0, 0), (0, 0, 1), (1, 1, 10**9)]:
            self.compare(nodes, edges, dict(zip(nodes[1:], costs)),
                         [{"practice", "proof"}, {"sets", "proof"}])
        self.compare(nodes, edges, {}, [set()])
        self.compare(nodes, edges | {("test", "proof")}, {}, [])
        self.compare(nodes, edges, {n: 0 for n in nodes}, [])
        self.compare(nodes, {("practice", "practice")}, {"practice": 0}, [{"practice"}])

    def test_source_stability_and_non_enumerative_search(self):
        options = [f"remedy{i}" for i in range(64)]
        nodes = ["intro", "question", "end", *options]
        edges = {(x, "end") for x in options}
        cover = [set(options[i:i+2]) for i in range(0, len(options), 2)]
        # 2**32 minimal covers before considering possible orders.
        result = planner.solve(nodes, edges, {x: i % 2 for i, x in enumerate(options)}, cover)
        self.assertEqual(result["status"], "optimal", result)
        self.assertEqual(result["order"], ["intro", "question", *options[::2], "end"])
        self.assertEqual(result["cost"], 0)
