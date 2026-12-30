"""Synthetic PDF byte fixtures exercise records only. They do not simulate reading."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import tempfile
import unittest

import rendered


class RenderedTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.digest = sha256(b"teaching plan").hexdigest()
        self.steps = [{"id": "start", "role": "problem"}, {"id": "term", "role": "define"},
                      {"id": "argument", "role": "prove"}, {"id": "end", "role": "conclude"}]
        self.pdf = b"%PDF-1.7\n% synthetic hash fixture\n%%EOF\n"
        self.inventory = {
            "sha256": sha256(self.pdf).hexdigest(), "plan": self.digest, "page_count": 2,
            "patterns": {"RS001": "Anaphora"},
            "elements": {
                "intro": {"kind": "paragraph", "page": 1},
                "def": {"kind": "definition", "page": 1},
                "proof": {"kind": "proof", "page": 1},
                "decision": {"kind": "conclusion", "page": 2},
                "contrast": {"kind": "pattern", "page": 1, "pattern": "RS001", "note": "n"},
                "n": {"kind": "footnote", "page": 1, "pattern": "RS001", "name": "Anaphora",
                      "explanation": "Each line starts with the same condition."},
            },
        }
        self.mapping = {"intro": ["start", "term"], "def": ["term"], "proof": ["argument"],
                        "decision": ["end"], "contrast": ["start"], "n": ["start"]}

    def save(self, name="print"):
        folder = self.root / name
        folder.mkdir(exist_ok=True)
        (folder / "inventory.json").write_text(json.dumps(self.inventory), encoding="utf-8")
        (folder / "mapping.json").write_text(json.dumps(self.mapping), encoding="utf-8")
        (folder / "output.pdf").write_bytes(self.pdf)
        return folder

    def check(self, *editions):
        return rendered.check(self.root, list(editions or ["print"]), self.digest, self.steps)

    def another_occurrence(self, page):
        elements = self.inventory["elements"]
        elements["second"] = dict(elements["contrast"], page=page, note="n2")
        elements["n2"] = dict(elements["n"], page=page)
        self.mapping.update(second=["end"], n2=["end"])

    def test_distinct_editions_and_reverse_mapping(self):
        self.save()
        self.another_occurrence(2)
        self.save("screen")
        result = self.check("print", "screen")
        self.assertEqual(result["print"]["reverse"]["term"], ["intro", "def"])
        self.assertEqual(result["screen"]["patterns"], 2)
        self.assertEqual(result["print"]["patterns"], 1)
        self.inventory["patterns"]["RS001"] = "Another name"
        self.save("screen")
        with self.assertRaisesRegex(ValueError, "inconsistent"):
            self.check("print", "screen")
        with self.assertRaisesRegex(ValueError, "absent"):
            self.check("print", "absent")

    def test_missing_either_direction_and_type_confusion(self):
        original = self.mapping.copy()
        for key, value in (("intro", []), ("intro", ["unknown"]), ("intro", ["term", "term"]),
                           ("proof", ["start"]), ("extra", ["argument"])):
            self.mapping = dict(original, **{key: value})
            self.save()
            with self.assertRaises(ValueError):
                self.check()
        del self.mapping["extra"]
        del self.mapping["intro"]
        self.save()
        with self.assertRaisesRegex(ValueError, "mapping"):
            self.check()
        # A generic paragraph cannot stand in for a proof.
        self.mapping = original
        self.inventory["elements"]["proof"]["kind"] = "paragraph"
        self.save()
        with self.assertRaisesRegex(ValueError, "typed block"):
            self.check()
        self.steps.append({"id": "untaught", "role": "background"})
        self.inventory["elements"]["proof"]["kind"] = "proof"
        self.save()
        with self.assertRaisesRegex(ValueError, "untaught"):
            self.check()

    def test_rhetorical_occurrence_restrictions(self):
        self.another_occurrence(1)
        self.save()
        with self.assertRaisesRegex(ValueError, "repeated"):
            self.check()
        self.another_occurrence(2)
        saved = deepcopy(self.inventory)
        for key, changes in [("second", {"note": "n"}), ("second", {"note": "missing"}),
                             ("n2", {"page": 1}), ("n2", {"explanation": "   "}),
                             ("n2", {"name": "Invented name"}), ("n2", {"pattern": "missing"}),
                             ("decision", {"page": 3}), ("decision", {"page": True})]:
            with self.subTest(changes=changes):
                self.inventory = deepcopy(saved)
                self.inventory["elements"][key].update(changes)
                self.save()
                with self.assertRaises(ValueError):
                    self.check()
        self.inventory = saved
        self.mapping["n2"] = ["start"]
        self.save()
        with self.assertRaisesRegex(ValueError, "mismatched"):
            self.check()

    def test_digest_and_duplicate_key(self):
        folder = self.save()
        (folder / "output.pdf").write_bytes(self.pdf + b"changed")
        with self.assertRaisesRegex(ValueError, "PDF digest"):
            self.check()
        self.save()
        (folder / "mapping.json").write_text('{"intro":[],"intro":[]}', encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "duplicate JSON"):
            self.check()
        self.inventory["plan"] = "0" * 64
        self.save()
        with self.assertRaisesRegex(ValueError, "plan digest"):
            self.check()

    def test_paths_and_size(self):
        folder = self.save()
        for edition in ("..", "../print", "/tmp", ".", "a/b", "a\\b"):
            with self.assertRaisesRegex(ValueError, "invalid editions"):
                self.check(edition)
        with self.assertRaises(ValueError):
            self.check("print", "print")
        with (folder / "mapping.json").open("wb") as stream:
            stream.truncate(2 * 1024 * 1024 + 1)
        with self.assertRaisesRegex(ValueError, "size"):
            self.check()

    def test_reject_links(self):
        folder = self.save()
        try:
            (self.root / "screen").symlink_to(folder, target_is_directory=True)
        except OSError:
            self.skipTest("symlink creation unsupported")
        with self.assertRaisesRegex(ValueError, "unsafe"):
            self.check("screen")
        (folder / "output.pdf").rename(self.root / "another.pdf")
        (folder / "output.pdf").symlink_to(self.root / "another.pdf")
        with self.assertRaisesRegex(ValueError, "unsafe"):
            self.check()
