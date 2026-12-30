"""Independent small mathematical checks for the two synthetic tasks."""
from itertools import combinations, product
import unittest


def feasible(cells, allowed, commands):
    # Try every deterministic decision table, including unusable outputs.
    for table in product(commands, repeat=max(cells) + 1):
        if all(table[y] in permitted for y, permitted in zip(cells, allowed)):
            return True
    return False


def intersection_test(cells, allowed):
    return all(set.intersection(*(actions for obs, actions in zip(cells, allowed) if obs == y))
               for y in set(cells))


class BoardTests(unittest.TestCase):
    def test_criterion_against_every_table_for_three_cases(self):
        commands = range(3)
        subsets = [set(c) for n in range(4) for c in combinations(commands, n)]
        for cells in product(range(2), repeat=3):
            for allowed in product(subsets, repeat=3):
                self.assertEqual(feasible(cells, allowed, commands), intersection_test(cells, allowed))

    def test_observation_repair_cannot_restore_missing_command(self):
        allowed = [{"L", "M", "R"}, {"NONE"}]
        commands = set.union(*allowed)
        self.assertFalse(feasible([0, 0], allowed, commands))
        self.assertTrue(feasible([0, 1], allowed, commands))
        self.assertFalse(feasible([0, 1], allowed, commands - {"NONE"}))

    def test_cartridges_need_two_readings(self):
        allowed = [{"blue", "grey"}, {"grey", "red"}, {"red", "blue"}]
        self.assertTrue(all(a & b for a, b in combinations(allowed, 2)))
        self.assertFalse(feasible([0, 0, 0], allowed, set.union(*allowed)))
        self.assertTrue(feasible([0, 0, 1], allowed, {"grey", "red"}))
