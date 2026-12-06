"""Reassess synthetic observations at fixed times. No live clock is required."""

import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


HERE = Path(__file__).resolve().parent


class Cutoff(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve()
        for name in ("case.eal", "tools.toml", "instrument.json", "calibration.json", "delivery.json"):
            shutil.copy(HERE / name, self.root)

    def call(self, *args):
        return json.loads(subprocess.check_output(
            ["eal", "--workspace", self.root, "--registry", self.root / "tools.toml", *args],
            cwd=self.root, text=True,
        ))

    def check_conditions(self, calibrated, available, *, measured=59, received=60,
                         recipient="duty engineer"):
        source = self.root / "instrument.json"
        record = json.loads(source.read_text())
        record["observed_at"] = f"2020-01-01T{9 + measured // 60:02}:{measured % 60:02}:00Z"
        record["value"]["measured_min"] = measured
        source.write_text(json.dumps(record))
        source = self.root / "delivery.json"
        receipt = json.loads(source.read_text())
        receipt["value"].update(received_min=received, recipient=recipient)
        source.write_text(json.dumps(receipt))

        collection = self.call("collect", "case.eal", "--context", "{}")

        def assess(now):
            return self.call("reason", "case.eal", "--context", "{}",
                             "--collection", collection["collection_id"], "--now", now)

        result = assess("2020-01-01T10:05:00Z")
        self.assertTrue(result["valid"] and result["complete"])
        self.assertEqual(result["evidence"]["reading"]["status"], "available")
        if recipient != "duty engineer":
            # The times still match. The separate premise about the recipient fails.
            self.assertEqual(result["evidence"]["within_window"]["status"], "available")
            self.assertEqual(result["evidence"]["receipt"]["status"], "unavailable")
        for name, ok in (("calibrated", calibrated), ("available", available),
                         ("both", calibrated and available)):
            self.assertEqual(result["claims"][name]["status"], "supported" if ok else "unsupported")
        # Only the review instant changes. The reading is now over one hour old.
        later = assess("2020-01-01T11:01:00Z")
        self.assertIn("stale_observation", later["evidence"]["reading"]["availability_issues"])
        self.assertEqual(later["claims"]["both"]["status"], "unsupported")

    def test_both_inclusive_limits(self):
        self.check_conditions(True, True)

    def test_late_receipt(self):
        self.check_conditions(True, False, received=61)

    def test_different_recipient(self):
        self.check_conditions(True, False, recipient="observer")

    def test_measurement_after_calibration(self):
        self.check_conditions(False, True, measured=60)


if __name__ == "__main__":
    unittest.main()
