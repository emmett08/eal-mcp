"""Versioned ETO dependencies across and within PPL chapters."""
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from core import Problem, fingerprint, load_json
import main
import sources


class MathReferences(unittest.TestCase):
    def setUp(self):
        self.first = {
            "eto:model.A1": ["assumption:scope.Finite@2"],
            "eto:model.A2": ["assumption:scope.Table@1", "requires:scope.Finite@2"],
            "eto:model.D1": ["def:choice.Menu", "math:choice.Menu@1"],
            "eto:model.C2": ["math:choice.Common@3", "requires:scope.Table@1", "requires:scope.Finite@2"],
        }
        self.refs = ["applies:choice.Menu@1", "uses:choice.Menu", "applies:choice.Common@3",
                     "requires:scope.Finite@2", "requires:scope.Table@1"]
        self.second = {"eto:receiver.W1": self.refs}

    def test_same_examples_as_standalone_resolver(self):
        root = Path(__file__).resolve().parents[2] / "examples/eto/mathematics"
        chapters = []
        for name in ("actions", "abstraction"):
            index = main.frontend("eto", (root / (name + ".eto")).read_bytes())
            chapters.append({f"eto:{name}.{site}": refs for site, refs in index.items()})
        self.assertEqual(sources.math_references(chapters), [])
        use = chapters[1]["eto:abstraction.W1"]
        self.assertEqual(use[0], "applies:actions.Choice@3")
        use.remove("requires:actions.Tables@2")
        with self.assertRaisesRegex(Problem, "requires:actions.Tables@2"):
            sources.math_references(chapters)

    def test_document_order_is_fixed_by_the_plan(self):
        steps = [{"sources": ["eto:model.C2", "eto:receiver.W1"]}]
        for raw in (self.first | self.second, self.second | self.first):
            sites = sources.math_sites(raw, steps)
            self.assertEqual(sources.math_references([sites]), [])
        steps[0]["sources"].reverse()
        with self.assertRaisesRegex(Problem, "earlier"):
            sources.math_references([sources.math_sites(self.first | self.second, steps)])

    def test_external_is_provisional_until_composed(self):
        self.assertEqual(sources.math_references([self.second], chapter_only=True),
                         ["choice.Common", "choice.Menu", "scope.Finite", "scope.Table"])
        self.assertEqual(sources.math_references([self.first, self.second]), [])
        with self.assertRaisesRegex(Problem, "earlier"):
            sources.math_references([self.second])
        with self.assertRaisesRegex(Problem, "earlier"):
            sources.math_references([self.second, self.first])

    def test_versions_kinds_and_definition_uses(self):
        for old, new, code in [
            ("applies:choice.Common@3", "applies:choice.Common@4", "PPL_MATH_VERSION"),
            ("requires:scope.Finite@2", "requires:scope.Finite@1", "PPL_MATH_VERSION"),
            ("applies:choice.Common@3", "requires:choice.Common@3", "PPL_MATH_REFERENCE"),
            ("uses:choice.Menu", "uses:choice.Other", "PPL_MATH_REFERENCE"),
        ]:
            changed = [new if ref == old else ref for ref in self.refs]
            with self.subTest(new=new):
                with self.assertRaises(Problem) as failure:
                    sources.math_references([self.first, {"eto:receiver.W1": changed}])
                self.assertEqual(failure.exception.issue["code"], code)

    def test_assumptions_of_assumptions_and_theorems(self):
        for refs in (self.refs, ["requires:scope.Table@1"]):
            changed = [ref for ref in refs if ref != "requires:scope.Finite@2"]
            with self.subTest(refs=refs), self.assertRaisesRegex(Problem, "requires:scope.Finite@2"):
                sources.math_references([self.first, {"eto:receiver.W1": changed}])
        self.first["eto:model.C2"].remove("requires:scope.Finite@2")
        with self.assertRaisesRegex(Problem, "eto:model.C2"):
            sources.math_references([self.first], chapter_only=True)

    def test_versioned_definition_cannot_lose_its_pin(self):
        bare = {"eto:receiver.C1": ["uses:choice.Menu"]}
        with self.assertRaisesRegex(Problem, "applies:choice.Menu@1"):
            sources.math_references([self.first, bare])
        with self.assertRaisesRegex(Problem, "Premature"):
            sources.math_references([bare, self.first])
        self.assertEqual(sources.math_references([{"eto:model.D1": ["def:choice.Menu"]}, bare]), [])

    def test_conflicting_owners_and_self_or_later_uses(self):
        for site in [{"eto:other.C1": ["math:scope.Finite@3"]},
                     {"eto:other.A1": ["assumption:scope.Finite@2"]}]:
            with self.assertRaisesRegex(Problem, "repeats owner"):
                sources.math_references([self.first, site])
        for refs in [["math:choice.Common@3", "applies:choice.Common@3"],
                     ["applies:choice.Common@3"]]:
            with self.assertRaisesRegex(Problem, "before declaration"):
                sources.math_references([{"eto:start.C1": refs}, self.first], chapter_only=True)

    def test_chapter_check_after_repinning(self):
        source = Path(__file__).resolve().parents[2] / "examples/ppl/risks/circuit.ppl"
        contract = load_json(source.with_suffix(".requirements.json").read_text(encoding="utf-8"))
        prior = fingerprint(contract)
        text = source.with_suffix(".eto").read_text(encoding="utf-8").replace(
            "(risk:circuit.Contact,", "(assumption:meter.Contact@1, risk:circuit.Contact,")
        with TemporaryDirectory() as directory:
            root = Path(directory)
            for doc in contract["documents"].values():
                doc["path"] = Path(doc["path"]).name
            (root / "review.json").write_bytes(source.with_name("review.json").read_bytes())
            for version in (1, 2):
                raw = text.replace("5 W and 7 W.", f"5 W and 7 W (requires:meter.Contact@{version}, "
                                   "applies:power.Loss@3).").encode()
                (root / "circuit.eto").write_bytes(raw)
                contract["documents"]["eto:circuit"]["sha256"] = sha256(raw).hexdigest()
                plan = source.read_text(encoding="utf-8").replace(prior, fingerprint(contract))
                report = main.verify(plan.encode(), contract, root)
                if version == 1:
                    self.assertEqual(report["structure"], "pass", report["issues"])
                    self.assertEqual(report["math_providers"], "requires manuscript check")
                else:
                    self.assertEqual(report["issues"][0]["code"], "PPL_MATH_VERSION")
