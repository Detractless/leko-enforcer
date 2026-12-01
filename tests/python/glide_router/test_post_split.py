"""Three-way post split and the single in-RAM STT retry."""

import unittest
from types import SimpleNamespace
from unittest.mock import Mock

from voice.routing.glide.stages import run_post_split
from voice.session.turn_context import context

from . import resp, scripted


class PostSplitTests(unittest.TestCase):
    def setUp(self):
        context.reset_for_tests()

    def tearDown(self):
        context.reset_for_tests()

    def test_three_way_split_retries_gibberish_once(self):
        cases = (
            ("unsupported_feature_request", "unsupported_feature_request"),
            ("emotional_venting_or_hyperbole", "conversation_or_help"),
            ("gibberish_or_aborted", "gibberish_or_aborted"),
        )
        for label, expected in cases:
            engine = scripted({"unsupported_feature_request": resp(label)})
            result = run_post_split(engine.decide, "some utterance")
            self.assertEqual(result["predicted"], expected)
            self.assertEqual(result["needs_stt_retry"], label == "gibberish_or_aborted")
            self.assertEqual(result["skip_stt_retry"], label != "gibberish_or_aborted")

        retry = Mock(return_value="block reddit")
        context.set_retry_fn(retry)
        context.note_audio([0.1, 0.2])
        context.set_decision_engine(
            scripted(
                sequence=[
                    resp(
                        "out_of_scope_or_gibberish",
                        {"in_scope_blocker_or_habits": 0.2, "out_of_scope_or_gibberish": 0.8},
                        0.6,
                    ),
                    resp("gibberish_or_aborted"),
                ]
            )
        )
        calls = []

        def fallback(query, state, payload):
            calls.append(query)
            return {"action": "reply", "content": "ok"}

        out = context.route("hello test one two", SimpleNamespace(pending=None), "", fallback)
        self.assertEqual(retry.call_count, 1)
        self.assertEqual(calls, ["block reddit"])
        self.assertEqual(out, {"action": "reply", "content": "ok"})


if __name__ == "__main__":
    unittest.main()
