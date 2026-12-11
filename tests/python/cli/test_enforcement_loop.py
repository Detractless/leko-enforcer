"""Guardrails and safe binary checks for the native enforcement loop."""

import json
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
BINARY = ROOT / "target/release/leko"
LOOP_FILES = (
    "cli/src/services/enforcement_loop.rs", "cli/src/services/os_executor.rs",
    "cli/tests/status_evaluate.rs", "cli/tests/arguments.rs",
    "cli/tests/guardrails.rs", "cli/tests/store_atomic.rs",
)


class EnforcementLoopTests(unittest.TestCase):
    def test_shape_limits_hold(self):
        for relative in LOOP_FILES:
            text = (ROOT / relative).read_text(encoding="utf-8")
            self.assertLess(len(text.splitlines()), 350, relative)
            self.assertNotIn(chr(0x2014), text, relative)

    def test_no_live_targets_are_touched(self):
        forbidden = ("Projects/leko-enforcer", "LaunchAgents", "var/lib/leko", "8765")
        for relative in LOOP_FILES:
            text = (ROOT / relative).read_text(encoding="utf-8")
            for term in forbidden:
                self.assertNotIn(term, text, "{} contains {}".format(relative, term))

    def test_release_binary_and_suites_are_verified_externally(self):
        self.assertTrue(BINARY.exists(), "build the release binary before this check")
        with tempfile.TemporaryDirectory() as folder:
            store = Path(folder) / "rules.json"
            store.write_text(json.dumps({"version": 1, "rules": []}))
            result = subprocess.run(
                [str(BINARY), "enforce", str(store), "--once", "--dry-run",
                 "--at", "2026-01-01T12:00:00Z"],
                capture_output=True, text=True, timeout=10,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("Enforcement ticks: 1", result.stdout)

    def test_safety_policy_stays_unchanged(self):
        res = subprocess.run([str(BINARY), "settings", "--json"], capture_output=True, text=True, check=True)
        settings = json.loads(res.stdout)
        self.assertIs(settings["shadow_mode"], False)
        self.assertIs(settings["nsfw"], False)
        self.assertIs(settings["nsfw_overridable"], False)


if __name__ == "__main__":
    unittest.main()
