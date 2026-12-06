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

    def call(self, *args, expected_exit=0):
        result = subprocess.run(
            ["eal", "--workspace", self.root, "--registry", self.root / "tools.toml", *args],
            cwd=self.root, capture_output=True, text=True,
        )
        self.assertEqual(result.returncode, expected_exit, result.stderr or result.stdout)
        return json.loads(result.stdout)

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

        self.assert_decision(calibrated, available, recipient=recipient)

    def assert_decision(self, calibrated, available, *, recipient="duty engineer",
                        invalid=None, duplicate=False):
        collection = self.call("collect", "case.eal", "--context", "{}",
                               expected_exit=1 if duplicate else 0)
        if duplicate:
            self.assertIn("EAL_JSON_DUPLICATE", collection["records"][invalid]["error"]["message"])

        def assess(now):
            return self.call("reason", "case.eal", "--context", "{}",
                             "--collection", collection["collection_id"], "--now", now)

        result = assess("2020-01-01T10:05:00Z")
        self.assertTrue(result["valid"] and result["complete"])
        if invalid:
            affected = {
                "reading": ("coverage", "within_window"),
                "certificate": ("coverage",),
                "receipt": ("within_window",),
            }
            for name in (invalid, *affected[invalid]):
                self.assertEqual(result["evidence"][name]["status"], "unavailable", name)
        else:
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

    def test_fractional_ticks_preserve_only_independent_findings(self):
        for name, before, after, invalid, calibrated, available in (
            ("delivery", "60", "60.000000000000001", "receipt", True, False),
            ("instrument", "59", "59.000000000000001", "reading", False, False),
            ("calibration", "55", "55.0", "certificate", False, True),
            ("calibration", "59", "58.999999999999999", "certificate", False, True),
        ):
            with self.subTest(record=name, literal=after):
                path = self.root / (name + ".json")
                source = path.read_text()
                # Write the literal before any floating-point parser sees it.
                self.assertEqual(source.count(": " + before), 1)
                path.write_text(source.replace(": " + before, ": " + after))
                try:
                    self.assert_decision(calibrated, available, invalid=invalid)
                finally:
                    path.write_text(source)

    def test_duplicate_receipt_names_are_rejected_in_either_order(self):
        path = self.root / "delivery.json"
        source = path.read_text()
        for first, last in ((60, 61), (61, 60)):
            with self.subTest(last=last):
                path.write_text(source.replace(
                    '"received_min": 60',
                    rf'"received_min": {first}, "received\u005fmin": {last}',
                ))
                self.assert_decision(True, False, invalid="receipt", duplicate=True)

    def test_different_recipient(self):
        self.check_conditions(True, False, recipient="observer")

    def test_measurement_after_calibration(self):
        self.check_conditions(False, True, measured=60)


if __name__ == "__main__":
    unittest.main()
