"""Exercise the example through the registered host, including unresolved journals."""

import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


HERE = Path(__file__).resolve().parent


def render(journal):
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory).resolve()
        for name in ("tools.toml", "policy.json"):
            shutil.copy(HERE / name, root)
        (root / "journal.json").write_text(json.dumps(journal))

        def call(*args, data=None):
            return subprocess.check_output(
                args, cwd=root, text=True,
                input=None if data is None else json.dumps(data) + "\n",
            )

        call(sys.executable, HERE / "prepare.py", "--policy", "policy.json",
             "--journal", "journal.json", "--output", "case.eal")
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
        self.journal = json.loads((HERE / "journal.json").read_text())
        self.rows = self.journal["value"]["attempts"]

    def check_report(self, disposition, attempts):
        view, output = render(self.journal)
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
