"""Pivot stripping, weak aborts, and the asymmetric scope gate."""

import unittest
from types import SimpleNamespace

from voice.routing.glide.pivot import extract_post_pivot_payload
from voice.routing.glide.stages import route_turn
from voice.session.turn_context import context

from . import resp, scripted


class PivotScopeTests(unittest.TestCase):
    def setUp(self):
        context.reset_for_tests()

    def tearDown(self):
        context.reset_for_tests()

    def test_pivot_strip_and_standalone_cancel_exit(self):
        pivot = extract_post_pivot_payload("yeah okay actually no block Reddit")
        self.assertTrue(pivot["pivot_detected"])
        self.assertEqual(pivot["final_payload"], "block Reddit")
        cancel = extract_post_pivot_payload("never mind")
        self.assertTrue(cancel["standalone_cancel"])

        engine = scripted({"final_abort_or_keep_as_is": resp("final_wants_change")})
        result = route_turn(engine.decide, "yeah okay actually no block Reddit", "tier1_outcome")
        self.assertTrue(result["pivot_detected"])
        self.assertEqual(result["final_payload"], "block Reddit")
        self.assertTrue(result["path"].startswith("pivot_then_"))
        cancelled = route_turn(engine.decide, "never mind", "tier1_outcome")
        self.assertEqual(cancelled["path"], "standalone_cancel_immediate_exit")
        self.assertEqual(cancelled["calls"], 0)

    def test_weak_moment_pullback_aborts_and_clear_pending_action(self):
        ctx = context.get_turn_context()
        ctx.pending_action = {"id": "pending-1"}
        ctx.active_draft = {"id": "draft-1"}
        engine = scripted({"final_abort_or_keep_as_is": resp("final_abort_or_keep_as_is")})
        context.set_decision_engine(engine)
        calls = []

        def fallback(query, state, payload):
            calls.append(query)
            return {"action": "tool_call"}

        out = context.route(
            "yeah okay actually no leave it",
            SimpleNamespace(pending={"id": "pending-1"}),
            "",
            fallback,
        )
        self.assertIsNone(out)
        self.assertIsNone(ctx.pending_action)
        self.assertEqual(ctx.active_draft, {"id": "draft-1"})
        self.assertEqual(calls, [])

    def test_asymmetric_scope_gate_only_exits_on_confident_out_of_scope(self):
        in_scope = scripted(
            {
                "in_scope_blocker_or_habits": resp(
                    "in_scope_blocker_or_habits",
                    {"in_scope_blocker_or_habits": 0.55, "out_of_scope_or_gibberish": 0.45},
                    0.10,
                )
            }
        )
        result = route_turn(in_scope.decide, "block reddit", "tier1_outcome")
        self.assertTrue(result["path"].startswith("tier1_"))
        out_of_scope = scripted(
            sequence=[
                resp(
                    "out_of_scope_or_gibberish",
                    {"in_scope_blocker_or_habits": 0.30, "out_of_scope_or_gibberish": 0.70},
                    0.40,
                ),
                resp("gibberish_or_aborted"),
            ]
        )
        result = route_turn(out_of_scope.decide, "skibidi", "tier1_outcome")
        self.assertEqual(result["path"], "unsupported_venting_gibberish_split")
        self.assertEqual(result["predicted"], "gibberish_or_aborted")
        self.assertTrue(result["needs_stt_retry"])


if __name__ == "__main__":
    unittest.main()
