"""Adversarial checks of both route implementations against explicit paths."""
from itertools import product
import subprocess
import unittest
from unittest.mock import patch

import routes


def event(name, *needs, role="derive", **fields):
    return {"id": name, "role": role, "needs": list(needs), **fields}


def enumerate_paths(steps, imports, optional, shortcuts):
    """Small oracle: enumerate vertex subsets, then replay each actual path.

    On withdrawal, scan all surviving facts to a fixed point. Do not use the
    production path propagation or its support and reverse-dependency indices.
    """
    names = [step["id"] for step in steps]
    required = set(names) - optional
    found, bad = [], []
    for bits in product([False, True], repeat=len(steps) - 2):
        indices = [0] + [i for i, visit in enumerate(bits, 1) if visit] + [len(steps) - 1]
        if any(b != a + 1 and (names[a], names[b]) not in shortcuts
               for a, b in zip(indices, indices[1:])):
            continue
        path = [names[i] for i in indices]
        facts = {k: set() for k in imports}
        seen = set(imports)
        for i in indices:
            step = steps[i]
            needs = set(step["needs"])
            withdraw = set(step.get("withdraw", []))
            if not ((needs | withdraw) <= facts.keys() and set(step.get("history", [])) <= seen):
                bad.append(path)
                break
            for target in withdraw:
                del facts[target]
            while any(deps - facts.keys() for deps in facts.values()):
                facts = {key: deps for key, deps in facts.items() if deps <= facts.keys()}
            facts[names[i]] = set() if step["role"] == "revise" else needs
            seen.add(names[i])
        else:
            if required - set(path):
                bad.append(path)
            found.append(set(facts))
    return bad, found


class RouteTests(unittest.TestCase):
    def test_change_preserves_history_and_conditional_theory(self):
        steps = [event("general", "axioms"), event("single", role="assume"),
                 event("board", "general", "single"), event("selection", "board"),
                 event("expand", "single", "selection", role="revise", withdraw=["single"]),
                 event("new-model", "expand", "general"),
                 event("compare", "new-model", role="compare", history=["selection"])]
        result = routes.analyse(steps, {"axioms"}, set(), [])
        self.assertEqual(result["issues"], [])
        self.assertEqual(result["expired"], {"expand": ["board", "selection", "single"]})
        self.assertEqual(result["active"], ["axioms", "compare", "expand", "general", "new-model"])
        steps.append(event("mistake", "selection"))
        issue, = routes.analyse(steps, {"axioms"}, set(), [])["issues"]
        self.assertEqual((issue["code"], issue["step"]), ("PPL_ROUTE_NEED", "mistake"))
        self.assertIn("selection", issue["message"])

    def test_checkpoint_does_not_resurrect_live_dependencies(self):
        steps = [event("a", "import"), event("b", "a", role="compare", history=["a"]),
                 event("cut", "a", role="revise", withdraw=["import"]),
                 event("record", "cut", role="compare", history=["b"]),
                 event("repeat", role="revise", withdraw=["a"])]
        result = routes.analyse(steps, {"import"}, set(), [])
        self.assertEqual(result["expired"], {"cut": ["a", "b", "import"], "repeat": []})
        self.assertIn("record", result["active"])
        self.assertEqual([e["code"] for e in result["issues"]], ["PPL_ROUTE_WITHDRAW"])

    def test_skipped_optional_cannot_supply_history_or_be_withdrawn(self):
        steps = [event("start"), event("extra"), event("end", role="revise",
                                                    withdraw=["extra"], history=["extra"])]
        result = routes.analyse(steps, set(), {"extra"}, [("start", "end")])
        self.assertEqual({e["code"] for e in result["issues"]},
                         {"PPL_ROUTE_HISTORY", "PPL_ROUTE_WITHDRAW"})
        self.assertEqual(result["expired"], {"end": ["extra"]})

    def test_solver_never_executes_source_identifiers(self):
        name = "a)\n(exit)\n;"
        script = routes.smt([event(name), event("b", name)], set(), set(), [])
        self.assertNotIn("(exit)", script)
        self.assertEqual(script.count("(check-sat)"), 1)

    def test_incomplete_search_is_not_verification(self):
        args = ([event("a")], set(), set(), [])
        with patch.object(routes, "_query", return_value="unavailable"):
            self.assertEqual(routes.solve(*args)["status"], "unavailable")
        for answer in ["", "unknown", "sat\n()", "sat\n((r0 true)(r0 false))",
                       "sat\n((r0 false))", "sat\n((r0 true))\n(error)", "unsat\n(error)"]:
            with patch.object(routes, "_query", return_value=answer):
                self.assertEqual(routes.solve(*args)["status"], "unknown")
        with patch.object(routes, "_query", side_effect=subprocess.TimeoutExpired("/private", 1)):
            result = routes.solve(*args)
            self.assertEqual(result["status"], "unknown")
            self.assertNotIn("/private", str(result))
        for limit in [0, -1, float("nan"), True, 2**32]:
            self.assertEqual(routes.solve(*args, timeout_ms=limit)["status"], "unknown")


class Z3Routes(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        answer = routes.solve([event("a")], set(), set(), [])
        if answer["status"] == "unavailable":
            raise unittest.SkipTest("Z3 unavailable. Formal route verification is outstanding.")
        if answer["status"] != "unsat":
            raise AssertionError(answer)

    def compare(self, steps, imports, optional, jumps):
        bad, outputs = enumerate_paths(steps, imports, optional, jumps)
        result = routes.analyse(steps, imports, optional, jumps)
        solver = routes.solve(steps, imports, optional, jumps)
        self.assertEqual(bool(result["issues"]), bool(bad))
        if bad:
            self.assertEqual(solver["status"], "sat")
            self.assertIn(solver["route"], bad)
        else:
            self.assertEqual(solver["status"], "unsat")
            self.assertEqual(set(result["active"]), set.intersection(*outputs))

    def test_exhaustive_small_routes_and_mutations(self):
        # 32 graphs/interpretations with 1–6 paths apiece. The distinction
        # between active and historical uses changes the expected verdict.
        for a, b, c, revoke, historical in product([False, True], repeat=5):
            with self.subTest(choices=(a, b, c), revoke=revoke, historical=historical):
                steps = [event("start"), event("note"), event("proof", "local"),
                         event("apply", "proof"), event("expand", "local", role="revise",
                                                       withdraw=["local"] if revoke else []),
                         event("end", role="compare", history=["apply"]) if historical
                         else event("end", "apply")]
                choices = [("start", "proof"), ("start", "apply"), ("apply", "end")]
                jumps = [pair for pair, take in zip(choices, (a, b, c)) if take]
                self.compare(steps, {"local"}, {"note", "expand"}, jumps)

    def test_negative_cases(self):
        self.compare([event("use", "late"), event("late")], set(), set(), [])
        self.compare([event("a"), event("end", "absent")], set(), set(), [])
        self.compare([event("a"), event("b", role="revise", withdraw=["missing"])],
                     set(), set(), [])
        for field in ("history", "withdraw"):
            steps = [event("a"), event("optional"), event("end", role="revise",
                                                          **{field: ["optional"]})]
            self.compare(steps, set(), {"optional"}, [("a", "end")])
        self.compare([event("a"), event("b"), event("end")], set(), set(), [("a", "end")])

    def test_wide_branching_without_route_enumeration(self):
        steps = [event("s0")]
        optional, shortcuts = set(), []
        for i in range(96):
            optional.add(f"note{i}")
            steps.extend([event(f"note{i}"), event(f"s{i+1}", f"s{i}")])
            shortcuts.append((f"s{i}", f"s{i+1}"))
        # 2**96 routes, each with every mandatory event.
        self.assertEqual(routes.analyse(steps, set(), optional, shortcuts)["issues"], [])
        self.assertEqual(routes.solve(steps, set(), optional, shortcuts)["status"], "unsat")
