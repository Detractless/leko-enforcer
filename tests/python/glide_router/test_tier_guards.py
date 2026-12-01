"""Capability guard, tier loop-back, and borderline literal-command guard."""

import unittest

from voice.routing.glide.stages import route_turn

from . import resp, scripted


class TierGuardTests(unittest.TestCase):
    def test_capability_guard_tier2c_first_then_tier2a(self):
        engine = scripted(
            {
                "change_state": resp("change_state", {"change_state": 0.9, "inspect_state": 0.05, "conversation_or_help": 0.05}),
                "create_rule": resp("request_pass"),
                "ask_general_capability": resp("ask_general_capability"),
                "explain_term": resp("ask_capability"),
            }
        )
        result = route_turn(engine.decide, "Can I have a brief pass to open the blocked page?", "tier1_outcome")
        self.assertEqual(result["predicted"], "conversation_or_help")
        tier2_calls = [q for q in engine.calls if q == "Which specific request type best matches the user?"]
        self.assertEqual(len(tier2_calls), 2)
        self.assertTrue(any("capable of or supports" in q for q in engine.calls))

        looped = scripted(
            {
                "change_state": resp("change_state", {"change_state": 0.9, "inspect_state": 0.05, "conversation_or_help": 0.05}),
                "create_rule": resp("request_pass"),
                "ask_general_capability": resp("ask_general_capability"),
                "explain_term": resp("none_of_these"),
            }
        )
        result = route_turn(looped.decide, "Can I have a brief pass to open the blocked page?", "tier1_outcome")
        self.assertEqual(result["predicted"], "change_state")

    def test_loopback_margins_and_dual_none_preserves_conversation(self):
        dual_none = scripted(
            {
                "change_state": resp(
                    "conversation_or_help",
                    {"conversation_or_help": 0.90, "change_state": 0.05, "inspect_state": 0.05},
                    0.9,
                ),
                "explain_term": resp("none_of_these"),
                "create_rule": resp("none_of_these"),
            }
        )
        result = route_turn(dual_none.decide, "Thanks, that makes sense.", "tier1_outcome")
        self.assertEqual(result["predicted"], "conversation_or_help")
        self.assertEqual(result["path"], "tier1_strong_conversation_dual_none")

        narrow = scripted(
            {
                "change_state": resp(
                    "change_state",
                    {"change_state": 0.60, "conversation_or_help": 0.35, "inspect_state": 0.05},
                    0.10,
                ),
                "create_rule": resp("create_rule"),
            }
        )
        result = route_turn(narrow.decide, "block reddit", "tier1_outcome")
        self.assertTrue(result["loopback"])
        self.assertEqual(result["path"], "tier1_top2_tier2_loopback")

    def test_borderline_guard_zero_cost_on_confident_commands(self):
        confident = scripted()
        route_turn(confident.decide, "block reddit", "tier1_outcome")
        self.assertFalse(any("serious, literal command" in q for q in confident.calls))

        borderline = scripted(
            {
                "change_state": resp("change_state", {"change_state": 0.9, "inspect_state": 0.05, "conversation_or_help": 0.05}, 0.40),
                "create_rule": resp("create_rule"),
                "hyperbole_venting_or_bargaining": resp("hyperbole_venting_or_bargaining"),
            }
        )
        result = route_turn(borderline.decide, "I will lock myself out of the whole internet forever", "tier1_outcome")
        self.assertEqual(result["predicted"], "conversation_or_help")
        self.assertTrue(any("serious, literal command" in q for q in borderline.calls))


if __name__ == "__main__":
    unittest.main()
