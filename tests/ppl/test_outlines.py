"""Cross-chapter source discovery is independent of the proposed reading order."""
from pathlib import Path
import tempfile
import unittest

from core import Problem
import main
import outlines


class OutlineTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.base = Path(folder.name)
        self.root = self.base / "book"
        self.root.mkdir()

    def put(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text + "\n", encoding="utf-8")

    def test_later_filename_can_be_a_provider(self):
        self.put("1.eto", "C₁ Find the mark (uses:meter.Scale).")
        self.put("part/9.eto", "C₁ Use a reading.\n    D₁ A scale is a set of marks (def:meter.Scale).")
        report = outlines.scan(self.root, main.frontend)
        self.assertEqual(report["structure"], "pass")
        self.assertEqual(report["files"], 2)
        self.assertEqual(report["cross_chapter_uses"], 1)
        self.assertEqual(report["edges"][0], {
            "provider": "part/9.eto", "consumer": "1.eto",
            "terms": {"meter.Scale": {"definition": "D1", "uses": ["C1"]}}})

    def test_cycle_includes_the_return_edge(self):
        self.put("a.eto", "C₁ Read the dial (uses:b.Dial).\n    D₁ A mark (def:a.Mark).")
        self.put("b.eto", "C₁ Locate the mark (uses:a.Mark).\n    D₁ A dial (def:b.Dial).")
        report = outlines.scan(self.root, main.frontend)
        self.assertEqual(report["structure"], "fail")
        issue, = report["issues"]
        self.assertEqual(issue["code"], "PPL_OUTLINE_CYCLE")
        self.assertEqual(set(issue["cycle"]), {"a.eto", "b.eto"})
        self.assertEqual(issue["cycle"][0], issue["cycle"][-1])

    def test_missing_and_ambiguous_providers(self):
        self.put("a.eto", "C₁ Read the dial (uses:b.Dial).\n    D₁ A mark (def:a.Mark).")
        self.put("b.eto", "C₁ Locate the mark (uses:a.Mark).\n    D₁ Another mark (def:a.Mark).")
        report = outlines.scan(self.root, main.frontend)
        self.assertEqual({i["code"] for i in report["issues"]},
                         {"PPL_OUTLINE_MISSING", "PPL_OUTLINE_AMBIGUOUS"})
        self.assertEqual(report["edges"], [])

    def test_symlinks_and_non_sources_do_not_contribute(self):
        self.put("ignored.txt", "not an outline")
        (self.base / "outside").write_text("hidden", encoding="utf-8")
        try:
            (self.root / "link.eto").symlink_to(self.base / "outside")
            (self.root / "loop").symlink_to(self.root, target_is_directory=True)
        except OSError as exc:
            self.skipTest(str(exc))
        with self.assertRaisesRegex(Problem, "No regular"):
            outlines.scan(self.root, main.frontend)
        self.put("a.eto", "C₁ Only one file.")
        self.assertEqual(outlines.scan(self.root, main.frontend)["files"], 1)
