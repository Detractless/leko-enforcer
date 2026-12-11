"""Guardrails and safe binary checks for live passes."""

import json
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
BINARY = ROOT / "target/release/leko"


class NativePassTests(unittest.TestCase):
    def test_guardrails_hold(self):
        for relative in ("core/src/services/pass_state.rs", "core/src/models/pass.rs",
                         "cli/src/commands/proofs/request_pass.rs", "cli/src/commands/check_status.rs",
                         "cli/src/commands/edit_rule.rs"):
            text = (ROOT / relative).read_text(encoding="utf-8")
            self.assertLess(len(text.splitlines()), 350, relative)
            self.assertNotIn(chr(0x2014), text, relative)
        self.assertFalse((ROOT / "ui/web").exists())
        self.assertFalse((ROOT / "ui/pill").exists())

    def test_release_binary_and_suites_are_verified_externally(self):
        self.assertTrue(BINARY.exists(), "build the release binary before this check")
        with tempfile.TemporaryDirectory() as folder:
            base = Path(folder)
            store = base / "rules.json"
            state = base / "pass-state.json"
            rule = {
                "id": "r1", "name": "Study", "enabled": True,
                "target": {"kind": "specific_apps", "apps": ["a"]},
                "schedule": {"time_based": {"kind": "always_on_schedule"}, "usage_based": None},
                "penalty": "force_close_penalty",
                "pass": {"kind": "earn_pass", "requirement": {"countdown_pass": {"wait_seconds": 1}},
                         "length": {"kind": "timed_pass", "minutes": 1},
                         "cap": {"kind": "unlimited_passes"}},
                "seal": {"kind": "no_seal"},
                "created_at": "2026-01-01T00:00:00Z",
                "updated_at": "2026-01-01T00:00:00Z",
            }
            store.write_text(json.dumps({"version": 1, "rules": [rule]}))
            before = store.read_bytes()
            result = subprocess.run(
                [str(BINARY), "request-pass", "--store", str(store), "--id", "r1",
                 "--pass-state", str(state), "--json"],
                capture_output=True, text=True, timeout=10,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            value = json.loads(result.stdout)
            self.assertTrue(value["active"])
            self.assertTrue(state.exists())
            self.assertEqual(store.read_bytes(), before)


if __name__ == "__main__":
    unittest.main()
