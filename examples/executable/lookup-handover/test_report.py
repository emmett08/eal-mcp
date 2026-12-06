"""Exercise the example through the registered host, including unresolved journals."""

import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


HERE = Path(__file__).resolve().parent


def render(policy, journal, *, acquired=None):
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory).resolve()
        shutil.copy(HERE / "tools.toml", root)
        (root / "policy.json").write_text(json.dumps(policy))
        (root / "journal.json").write_text(json.dumps(journal))

        def call(*args, data=None):
            return subprocess.check_output(
                args, cwd=root, text=True,
                input=None if data is None else json.dumps(data) + "\n",
            )

        call(sys.executable, HERE / "prepare.py", "--policy", "policy.json",
             "--journal", "journal.json", "--output", "case.eal")
        if acquired is not None:
            # Assess the already generated program against new bytes. Native
            # admission must work even when preparation never saw these bytes.
            name, raw = acquired
            (root / name).write_text(raw)
        settings = ["--workspace", root, "--registry", root / "tools.toml"]
        call("eal", *settings, "register", "case.eal", "--entry-id", "lookup",
             "--claim", "disposition", "--context", "{}")
        assessment = json.loads(call(
            "eal", *settings, "assess-known", "lookup", "--claim", "disposition",
            "--now", "2026-11-15T09:01:00Z",
        ))
        request = dict(
            operation="get_known_packet", entry_id="lookup", claim="disposition",
            assessment_id=assessment["assessment_id"], view="claims",
            packet_limits=dict(max_bytes=65536, max_statement_bytes=4096),
        )
        packet = json.loads(call(
            "eal-host", *settings, "--exposure", "registered",
            "--known-entry", "lookup", data=request,
        ))
        view = packet.get("result", packet)
        output = json.loads(call(sys.executable, HERE / "report.py", data=packet))
        return view, output


class Handover(unittest.TestCase):
    def setUp(self):
        self.policy = json.loads((HERE / "policy.json").read_text())
        self.journal = json.loads((HERE / "journal.json").read_text())
        self.rows = self.journal["value"]["attempts"]

    def check_report(self, disposition, attempts, *, acquired=None):
        view, output = render(self.policy, self.journal, acquired=acquired)
        claim = view["claim_result"]
        self.assertEqual(output["assessment_id"], view["assessment_id"])
        self.assertEqual(output["disposition"], disposition)
        self.assertEqual(output["qualifying_attempts"], attempts)
        self.assertEqual(output["claim_status"], claim["status"])
        self.assertEqual(output["grounded_label"], claim["grounded_label"])
        self.assertIs(output["prose_verified"], claim["prose_verified"])
        self.assertIs(output["prose_verified"], False)
        self.assertEqual(output["claim_status"],
                         "unsupported" if attempts is None else "supported")
        self.assertEqual(
            output["causal_scope"],
            "These request and reply records alone cannot establish a cause of recovery.",
        )
        return output

    def test_own_reply_exactly_at_cutoff(self):
        self.check_report("close", ["A2"])

    def test_covered_negative(self):
        for row in self.rows:
            row["http_status"] = 503
        self.check_report("keep_open", [])

    def test_covered_empty_journal(self):
        self.rows.clear()
        self.check_report("keep_open", [])

    def test_uncovered_last_second(self):
        self.journal["value"]["complete_through_s"] = 41
        self.assertIsNone(self.check_report("insufficient", None)["scope"])

    def check_rejected(self, name, raw, reason):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "policy.json").write_text(json.dumps(self.policy))
            (root / "journal.json").write_text(json.dumps(self.journal))
            (root / name).write_text(raw)
            result = subprocess.run(
                [sys.executable, HERE / "prepare.py", "--policy", "policy.json",
                 "--journal", "journal.json", "--output", "case.eal"],
                cwd=root, capture_output=True, text=True,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(reason, result.stderr)
            self.assertFalse((root / "case.eal").exists())
        self.check_report("insufficient", None, acquired=(name, raw))

    def test_fractional_coverage_cannot_settle_either_disposition(self):
        # Preserve the decimal literal through both readers.
        for empty in (False, True):
            with self.subTest(empty=empty):
                if empty:
                    self.rows.clear()
                raw = json.dumps(self.journal).replace(
                    '"complete_through_s": 50', '"complete_through_s": 41.99999999999999999'
                )
                self.check_rejected("journal.json", raw, "complete_through_s")

    def test_epoch_nanosecond_before_cutoff(self):
        self.rows.clear()
        self.policy["value"]["scope"].update(change_s=1794733170, cutoff_s=1794733200)
        self.journal["value"]["complete_through_s"] = 1794733200
        self.check_report("keep_open", [])
        raw = json.dumps(self.journal).replace("1794733200", "1794733199.999999999")
        self.check_rejected("journal.json", raw, "complete_through_s")

    def test_types_survive_near_integer_rounding(self):
        for name, before, after, reason in (
            ("policy.json", '"change_s": 12', '"change_s": 12.0', "change_s"),
            ("policy.json", '"cutoff_s": 42', '"cutoff_s": 41.99999999999999999', "cutoff_s"),
            ("journal.json", '"request_s": 32', '"request_s": 32e0', "attempt"),
            ("journal.json", '"reply_s": 42', '"reply_s": 42.00000000000000001', "attempt"),
            ("journal.json", '"http_status": 200', '"http_status": 200.000000000000001', "attempt"),
        ):
            with self.subTest(field=before):
                data = self.policy if name == "policy.json" else self.journal
                raw = json.dumps(data)
                self.assertIn(before, raw)
                self.check_rejected(name, raw.replace(before, after), reason)

    def test_duplicate_names_in_nested_objects(self):
        for name, key, a, b in (
            ("policy.json", "cutoff_s", 42, 41),
            ("journal.json", "complete_through_s", 50, 41),
            ("journal.json", "reply_s", 42, 43),
        ):
            for first, last in ((a, b), (b, a)):
                with self.subTest(field=key, last=last):
                    source = json.dumps(self.policy if name == "policy.json" else self.journal)
                    escaped = key.replace("_", r"\u005f")
                    raw = source.replace(f'"{key}": {a}', f'"{key}": {first}, "{escaped}": {last}')
                    self.check_rejected(name, raw, "duplicate")

    def test_report_rejects_ambiguous_json_and_embedded_scope(self):
        view, _ = render(self.policy, self.journal)
        raw = json.dumps(view)
        duplicate_claim = raw.replace(
            '"claim": "disposition"', r'"cl\u0061im": "other", "claim": "disposition"'
        )
        scope = view["premise_claims"]["scope_known"]
        scope["statement"] = r'{"cutoff_s":41,"cutoff\u005fs":42}'
        for data in (duplicate_claim, json.dumps(view)):
            result = subprocess.run(
                [sys.executable, HERE / "report.py"], input=data,
                capture_output=True, text=True,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("duplicate JSON key", result.stderr)
            self.assertEqual(result.stdout, "")

    def test_mismatched_reply_with_known_scope(self):
        self.rows[1]["reply_to"] = "A1"
        self.assertIsNotNone(self.check_report("insufficient", None)["scope"])

    def test_full_journal(self):
        self.rows[:] = [
            dict(self.rows[1], id=f"B{i}", reply_to=f"B{i}") for i in range(8)
        ]
        output = self.check_report("close", [r["id"] for r in self.rows])
        self.assertEqual(len(output["qualifying_attempts"]), 8)


if __name__ == "__main__":
    unittest.main()
