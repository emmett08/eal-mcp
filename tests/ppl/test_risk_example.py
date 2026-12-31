"""Check the circuit example through both recognisers and the PPL verifier."""
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from core import fingerprint, load_json
import discovery
import main


ROOT = Path(__file__).resolve().parents[2]
PLAN = ROOT / "examples/ppl/risks/circuit.ppl"


class CircuitReview(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.raw = PLAN.read_bytes()
        cls.contract = load_json(PLAN.with_suffix(".requirements.json").read_text(encoding="utf-8"))

    def test_discover_occurrences_before_writing_a_plan(self):
        spec = {"format": "PPL-discovery/1", "documents": self.contract["documents"]}
        found = discovery.discover(ROOT, spec, main.frontend)
        self.assertEqual(found["anchors"]["eto:circuit.A1"], [
            "risk:circuit.Contact", "failure:F16.16", "fallacy:RA096", "assessment:circuit.ContactCheck"])
        self.assertIn("interacts:circuit.Contact", found["anchors"]["eto:circuit.G3"])
        self.assertIn("mitigates:circuit.Verification", found["anchors"]["eto:circuit.W2"])
        self.assertIn("remains:circuit.Contact", found["anchors"]["eto:circuit.UM1"])
        self.assertFalse(any(site.startswith("review:") for site in found["sites"]))

    def test_events_and_occurrences_round_trip(self):
        formatted = main.frontend("format", self.raw).encode("utf-8")
        self.assertEqual(formatted, self.raw)
        report = main.verify(formatted, self.contract, ROOT, details=True)
        self.assertEqual(report["structure"], "pass", report["issues"])
        self.assertEqual(report["semantic_adequacy"], "unassessed")
        trace = report["trace"]
        for step, site, refs in (
            ("contact", "A1", ["risk:circuit.Contact", "fallacy:RA096", "assessment:circuit.ContactCheck"]),
            ("checkContact", "UM1", ["mitigates:circuit.Contact", "remains:circuit.Contact",
                                       "assessment:circuit.ConnectionReview"]),
            ("verification", "G3", ["risk:circuit.Verification", "interacts:circuit.Contact"]),
            ("reconstruct", "W2", ["mitigates:circuit.Verification", "remains:circuit.Verification"]),
        ):
            for ref in refs:
                with self.subTest(ref=ref):
                    self.assertEqual(trace["anchor_uses"][ref], [step])
                    self.assertIn(("eto:circuit." + site, ref), trace["anchors"])

    def test_redirect_to_another_declared_risk_after_repinning(self):
        # The second control still cites verification as its challenge.
        # Redirect both its ETO edges, its PPL anchors and the matching contract
        # to the earlier contact risk. All names and digests remain valid.
        def redirect(text):
            for kind in ("mitigates", "remains"):
                text = text.replace(kind + ":circuit.Verification", kind + ":circuit.Contact")
            return text

        contract = deepcopy(self.contract)
        spec = contract["obligations"]["reconstruct"]
        spec["anchors"] = [redirect(a) for a in spec["anchors"]]
        with TemporaryDirectory() as folder:
            root = Path(folder)
            for name, doc in contract["documents"].items():
                path = root / doc["path"]
                path.parent.mkdir(parents=True, exist_ok=True)
                raw = (ROOT / doc["path"]).read_bytes()
                if name == "eto:circuit":
                    raw = redirect(raw.decode("utf-8")).encode("utf-8")
                    doc["sha256"] = sha256(raw).hexdigest()
                path.write_bytes(raw)
            changed = redirect(self.raw.decode("utf-8")).replace(
                fingerprint(self.contract), fingerprint(contract))
            report = main.verify(changed.encode("utf-8"), contract, root)
        self.assertEqual(report["structure"], "fail")
        self.assertEqual(report["issues"][0]["code"], "PPL_RISK_LINK", report["issues"])
        self.assertEqual(report["issues"][0]["step"], "reconstruct")
