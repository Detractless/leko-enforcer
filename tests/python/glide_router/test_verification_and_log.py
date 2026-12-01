"""Selective verification, style rotation, and atomic decision logging."""

import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from voice.routing.glide import config, decision_log
from voice.session.turn_context.context import TurnContext
from voice.session.turn_context.verification import next_style, should_verify


class VerificationLogTests(unittest.TestCase):
    def test_immediate_execution_for_low_risk_actions(self):
        self.assertFalse(should_verify("lookup", margin=0.9, low_risk=True, high_impact=True))
        self.assertFalse(should_verify("lookup", margin=0.9))
        self.assertTrue(should_verify("delete_rule", margin=0.9, high_impact=True))
        self.assertTrue(should_verify("change_state", margin=0.9, question_phrased=True))

    def test_verification_rotation_and_no_verify_after_abort(self):
        ctx = TurnContext()
        first = next_style(ctx)
        second = next_style(ctx)
        third = next_style(ctx)
        fourth = next_style(ctx)
        self.assertEqual(len({first, second, third}), 3)
        self.assertEqual(fourth, first)
        self.assertFalse(should_verify("change_state", margin=0.1, high_impact=True, aborted=True))
        self.assertTrue(should_verify("change_state", margin=0.1))

    def test_jsonl_atomic_append_and_configurable_path(self):
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder, "decision_log.jsonl")
            with patch.dict(os.environ, {"LEKO_DECISION_LOG_PATH": str(target)}):
                self.assertEqual(config.decision_log_path(), target)
                self.assertEqual(decision_log.read_decisions(), [])
                decision_log.append_decision({"utterance": "one", "outcome": "change_state"})
                decision_log.append_decision({"utterance": "two", "outcome": "conversation_or_help"})
                self.assertEqual(len(decision_log.read_decisions()), 2)
                with target.open("a", encoding="utf-8") as handle:
                    handle.write("not json\n")
                self.assertEqual(len(decision_log.read_decisions()), 2)
            missing = Path(folder, "missing.jsonl")
            self.assertEqual(decision_log.read_decisions(missing), [])


if __name__ == "__main__":
    unittest.main()
