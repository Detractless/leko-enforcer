"""Multi-turn entity injection, in-RAM TTL, and draft preservation."""

import os
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import patch

from voice.routing.glide import config
from voice.routing.glide.guards import needs_target_injection
from voice.session.turn_context.context import TurnContext, get_turn_context, reset_turn_context
from voice.session.turn_context.draft_builder import DraftBuilder


class MultiTurnTests(unittest.TestCase):
    def setUp(self):
        reset_turn_context()

    def tearDown(self):
        reset_turn_context()

    def test_last_entities_injected_only_when_target_missing(self):
        self.assertFalse(needs_target_injection({"target": "reddit"}, {"target": "instagrams"}, needs_target=True))
        self.assertTrue(needs_target_injection({}, {"target": "instagram"}, needs_target=True))
        self.assertFalse(needs_target_injection({}, {"target": "instagram"}, needs_target=False))
        self.assertFalse(needs_target_injection({}, {}, needs_target=True))

    def test_turn_context_ttl_and_no_disk_write(self):
        with tempfile.TemporaryDirectory() as folder:
            with patch.dict(os.environ, {"LEKO_SUPPORT_DIR": folder}), patch.object(config, "ttl_seconds", return_value=45.0):
                ctx = get_turn_context()
                start = time.monotonic()
                ctx.note_reply("blocked Reddit", {"target": "reddit"})
                self.assertGreaterEqual(ctx.expires_at - start, 45.0)
                self.assertLess(ctx.expires_at - start, 47.0)
                self.assertFalse(ctx.is_expired())
                ctx.expires_at = 0.0
                self.assertTrue(ctx.expire())
                self.assertEqual(ctx.last_assistant_reply, "")
                self.assertEqual(ctx.last_entities, {})
            self.assertEqual(list(Path(folder).iterdir()), [])

    def test_glossary_question_preserves_active_draft(self):
        ctx = TurnContext()
        ctx.active_draft = {"target": "reddit", "duration": "30 minutes"}
        builder = DraftBuilder()
        result = builder.answer_glossary_question(ctx)
        self.assertTrue(result["draft_preserved"])
        self.assertEqual(ctx.active_draft, {"target": "reddit", "duration": "30 minutes"})
        built = builder.build("block reddit for thirty minutes", {"target": "reddit"}, required=("target", "duration"))
        self.assertEqual(built["missing"], ["duration"])
        self.assertTrue(built["ask_seal"])


if __name__ == "__main__":
    unittest.main()
