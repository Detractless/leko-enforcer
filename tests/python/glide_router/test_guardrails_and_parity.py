"""Repository guardrails and a frozen replay of the verified Pass K outcomes."""

import subprocess
import unittest
from pathlib import Path

from voice.routing.glide.stages import route_turn

from . import resp, scripted

ROOT = Path(__file__).resolve().parents[3]
PROTECTED = [
    "src/daemon",
    "src/blocker-extension",
    "src/page-regions/regions.mjs",
    "enforcers",
    "voice/audio_io",
    "voice/normalization",
]
NEW_FILES = [
    "voice/routing/glide/__init__.py",
    "voice/routing/glide/config.py",
    "voice/routing/glide/decision_log.py",
    "voice/routing/glide/engine.py",
    "voice/routing/glide/guards.py",
    "voice/routing/glide/pivot.py",
    "voice/routing/glide/prompts.py",
    "voice/routing/glide/stages.py",
    "voice/session/turn_context/__init__.py",
    "voice/session/turn_context/context.py",
    "voice/session/turn_context/draft_builder.py",
    "voice/session/turn_context/verification.py",
]
NEW_DIRS = ["voice/routing/glide", "voice/session/turn_context", "tests/python/glide_router"]


class GuardrailParityTests(unittest.TestCase):
    def test_protected_paths_limits_and_policy_flags(self):
        result = subprocess.run(
            ["git", "-C", str(ROOT), "diff", "--quiet", "origin/main", "--", *PROTECTED],
            capture_output=True,
        )
        self.assertEqual(result.returncode, 0, result.stderr.decode(errors="replace"))
        self.assertLess(len((ROOT / "voice/session/runtime.py").read_text().splitlines()), 350)
        for rel in NEW_FILES:
            text = (ROOT / rel).read_text()
            self.assertLess(len(text.splitlines()), 350, rel)
            self.assertNotIn("\u2014", text, rel)
        for rel in NEW_DIRS:
            files = [item for item in (ROOT / rel).iterdir() if item.is_file()]
            self.assertLessEqual(len(files), 8, rel)
        policy = (ROOT / "cli/src/services/infrastructure.rs").read_text()
        self.assertIn('"shadow_mode": false', policy)
        self.assertIn('"nsfw_overridable": false', policy)

    def test_pass_k_frozen_predictions_reproduced(self):
        scope_in = resp("in_scope_blocker_or_habits", {"in_scope_blocker_or_habits": 0.95, "out_of_scope_or_gibberish": 0.05})
        scope_out = resp("out_of_scope_or_gibberish", {"in_scope_blocker_or_habits": 0.10, "out_of_scope_or_gibberish": 0.90}, 0.8)

        def replay(text, *responses):
            return route_turn(scripted(sequence=list(responses)).decide, text, "tier1_outcome")

        ack = replay(
            "Thanks, that makes sense.",
            scope_in,
            resp("conversation_or_help", {"conversation_or_help": 0.90, "change_state": 0.05, "inspect_state": 0.05}),
            resp("coaching_or_venting"),
        )
        self.assertEqual(ack["predicted"], "conversation_or_help")

        gibberish = replay("skibidi", scope_out, resp("gibberish_or_aborted"))
        self.assertEqual(gibberish["predicted"], "gibberish_or_aborted")
        self.assertTrue(gibberish["needs_stt_retry"])
        soundcheck = replay("hello test one two", scope_out, resp("gibberish_or_aborted"))
        self.assertEqual(soundcheck["predicted"], "gibberish_or_aborted")

        concrete = replay(
            "block reddit",
            scope_in,
            resp("change_state", {"change_state": 0.94, "inspect_state": 0.03, "conversation_or_help": 0.03}),
            resp("create_rule"),
        )
        self.assertEqual(concrete["predicted"], "change_state")

        pass_request = replay(
            "Can I have a brief pass to open the blocked page?",
            scope_in,
            resp("change_state", {"change_state": 0.93, "inspect_state": 0.03, "conversation_or_help": 0.04}),
            resp("request_pass"),
            resp("ask_general_capability"),
            resp("none_of_these"),
        )
        self.assertEqual(pass_request["predicted"], "change_state")

        capability = replay(
            "Can this app temporarily pause a blocking rule?",
            scope_in,
            resp("change_state", {"change_state": 0.93, "inspect_state": 0.03, "conversation_or_help": 0.04}),
            resp("request_pass"),
            resp("ask_general_capability"),
            resp("ask_capability"),
        )
        self.assertEqual(capability["predicted"], "conversation_or_help")

        abort = replay("yeah okay actually no leave it", resp("final_abort_or_keep_as_is"))
        self.assertTrue(abort["weak_moment_abort"])
        self.assertFalse(abort["needs_stt_retry"])


if __name__ == "__main__":
    unittest.main()
