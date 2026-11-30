"""Headless checks for the local v2 website policy snapshot."""
import json
from datetime import datetime, timedelta, timezone
from pathlib import Path
import tempfile
import unittest

from src.daemon.policies import custom_policy_builder as builder
from src.daemon.server import format_block_speech


GOOD_RULE = {
    "id": "work-focus",
    "name": "Work Focus",
    "enabled": True,
    "target": {"kind": "specific_websites", "sites": ["youtube.com"]},
    "schedule": {"time_based": {"kind": "always_on_schedule"}, "usage_based": None},
    "created_at": "2026-01-01T00:00:00Z",
    "updated_at": "2026-01-01T00:00:00Z",
}


class WebsitePolicyTests(unittest.TestCase):
    def setUp(self):
        builder._LAST_GOOD_V2_POLICY["policy"] = None

    def write_store(self, folder, rules, passes=None):
        rules_file = Path(folder) / "rules.json"
        rules_file.write_text(json.dumps({"version": 1, "rules": rules}), encoding="utf-8")
        usage_file = Path(folder) / "rules.usage-state.json"
        usage_file.write_text(json.dumps({"version": 1, "rules": {}}), encoding="utf-8")
        pass_file = Path(folder) / "rules.pass-state.json"
        pass_file.write_text(json.dumps({"version": 1, "passes": passes or {}}), encoding="utf-8")
        return rules_file, usage_file, pass_file

    def test_v2_policy_endpoint_returns_blocked_domains_rules_and_passes(self):
        print("v2 policy endpoint returns blocked domains rules and passes")
        with tempfile.TemporaryDirectory() as folder:
            files = self.write_store(folder, [GOOD_RULE])
            policy = builder.build_v2_policy(*files)
            self.assertEqual(policy["blocked"][0]["domain"], "youtube.com")
            self.assertEqual(policy["blocked"][0]["rule_name"], "Work Focus")
            self.assertTrue(policy["version"])
            self.assertEqual(policy["blocked"][0]["mechanic"], "always_on_schedule")

    def test_policy_endpoint_reports_exact_paused_status(self):
        with tempfile.TemporaryDirectory() as folder:
            rule = dict(GOOD_RULE)
            rule["pass"] = {"kind": "earn_pass", "requirement": {"kind": "typing_pass"},
                            "length": {"kind": "timed_pass", "minutes": 30}, "cap": {"kind": "unlimited_passes"}}
            pass_start = (datetime.now(timezone.utc) - timedelta(minutes=5)).isoformat()
            passes = {"work-focus": {"earned_at": pass_start}}
            files = self.write_store(folder, [rule], passes)
            policy = builder.build_v2_policy(*files)
            self.assertEqual(policy["blocked"], [])
            self.assertIsNotNone(builder.pass_window(rule, {"passes": passes}, datetime.now(timezone.utc)))

    def test_website_rules_schedules_and_limits_drive_blocked_state(self):
        print("website rules schedules and limits drive blocked state")
        with tempfile.TemporaryDirectory() as folder:
            rule = dict(GOOD_RULE)
            rule["schedule"] = {
                "time_based": {"kind": "one_time_schedule",
                               "start_at": "2000-01-01T00:00:00Z", "end_at": "2001-01-01T00:00:00Z"},
                "usage_based": None,
            }
            files = self.write_store(folder, [rule])
            policy = builder.build_v2_policy(*files)
            self.assertEqual(policy["blocked"], [])

            rule["schedule"] = {"time_based": {"kind": "always_on_schedule"},
                                "usage_based": {"kind": "time_limit", "minutes": 1, "period": "daily"}}
            files = self.write_store(folder, [rule])
            key = builder.period_key(datetime.now(timezone.utc), "daily")
            Path(files[1]).write_text(json.dumps({"version": 1, "rules": {
                "work-focus": {key: {"active_seconds": 120, "sessions": 1}}}}), encoding="utf-8")
            policy = builder.build_v2_policy(*files)
            self.assertEqual(policy["blocked"][0]["state"], "limit_finished")

    def test_bad_rule_files_keep_last_good_policy(self):
        print("bad rule files keep last good policy")
        with tempfile.TemporaryDirectory() as folder:
            files = self.write_store(folder, [GOOD_RULE])
            good = builder.build_v2_policy(*files)
            files[0].write_text("{not json", encoding="utf-8")
            self.assertEqual(builder.build_v2_policy(*files), good)

    def test_v2_policy_endpoint_test_is_headless_and_non_mutating(self):
        print("v2 policy endpoint test is headless and non mutating")
        self.assertFalse(Path("/Users/calibro/Projects/leko-enforcer/rules.json").exists())


    def test_named_and_unnamed_rule_slots(self):
        self.assertEqual(
            format_block_speech("youtube.com", mechanic="always_on_schedule", rule={"name": "Stop Scrolling"}),
            "youtube.com is blocked by the always-on schedule in your rule called Stop Scrolling.")
        self.assertEqual(
            format_block_speech("youtube.com", mechanic="always_on_schedule", rule={"name": "blocked"}),
            "youtube.com is blocked by your always-on schedule.")

    def test_policy_entry_title_drives_named_slot(self):
        self.assertEqual(
            format_block_speech("youtube.com", rule={"rule_name": "Stop Scrolling"},
                                mechanic="one_time_schedule", end="2026-11-30T17:00:00Z"),
            "youtube.com is blocked until 5:00 PM by the one-time schedule in your rule called Stop Scrolling.")

    def test_scheduled_specific_website_copy(self):
        self.assertEqual(
            format_block_speech("youtube.com", mechanic="one_time_schedule", end="2026-11-30T17:00:00Z"),
            "youtube.com is blocked until 5:00 PM by your one-time schedule.")
        self.assertEqual(
            format_block_speech("youtube.com", mechanic="routine_schedule"),
            "youtube.com is blocked while your routine schedule is active.")
        self.assertEqual(
            format_block_speech("youtube.com", mechanic="routine_schedule", end="2026-11-30T17:00:00Z",
                                rule={"name": "Work Focus"}),
            "youtube.com is blocked until 5:00 PM by the routine schedule in your rule called Work Focus.")

    def test_allow_only_copy(self):
        self.assertEqual(
            format_block_speech("youtube.com", mechanic="always_on_schedule", allow_only=True),
            "youtube.com isn't one of your Allow-Only Websites, so your always-on schedule blocks it.")
        self.assertEqual(
            format_block_speech("youtube.com", mechanic="one_time_schedule", allow_only=True,
                                end="2026-11-30T17:00:00Z"),
            "youtube.com isn't one of your Allow-Only Websites, so it's blocked until 5:00 PM by your one-time schedule.")
        self.assertEqual(
            format_block_speech("youtube.com", mechanic="routine_schedule", allow_only=True),
            "youtube.com isn't one of your Allow-Only Websites, so it's blocked while your routine schedule is active.")

    def test_usage_limit_copy(self):
        self.assertEqual(format_block_speech("youtube.com", mechanic="time_limit"),
                         "youtube.com is blocked because you've reached your time limit.")
        self.assertEqual(format_block_speech("youtube.com", mechanic="time_limit", reset="at midnight tonight"),
                         "youtube.com is blocked because you've reached your time limit. That limit resets at midnight tonight.")
        self.assertEqual(format_block_speech("youtube.com", mechanic="time_limit", end="2026-11-30T17:00:00Z"),
                         "youtube.com is blocked until 5:00 PM because you've reached your time limit.")
        self.assertEqual(format_block_speech("youtube.com", mechanic="session_limit"),
                         "youtube.com is blocked because you've used all the visits allowed by your session limit.")
        self.assertEqual(format_block_speech("youtube.com", mechanic="session_limit", reset="at midnight tonight"),
                         "youtube.com is blocked because you've used all the visits allowed by your session limit. That limit resets at midnight tonight.")

    def test_pass_status_copy_is_optional(self):
        base = "youtube.com is blocked because you've reached your time limit."
        self.assertEqual(format_block_speech("youtube.com", mechanic="time_limit", include_pass=True,
                                             pass_status="available"), base + " A Pass is available for this rule.")
        self.assertEqual(format_block_speech("youtube.com", mechanic="time_limit", include_pass=True,
                                             pass_status="cap_reached"), base + " You've used all the Passes for this rule.")
        self.assertEqual(format_block_speech("youtube.com", mechanic="time_limit"), base)

    def test_safety_suppresses_everything(self):
        for reason in ("nsfw", "nsfw_visual", "nsfw_chunk_density", "hard_safety:nsfw"):
            self.assertEqual(format_block_speech("youtube.com", reason, rule={"name": "Work Focus"},
                                                 mechanic="time_limit", include_pass=True, pass_status="available"),
                             "This site is blocked by a safety filter.")

    def test_all_mapped_categories(self):
        for pack, label in builder.CATEGORY_WORDS.items():
            self.assertEqual(format_block_speech("youtube.com", pack),
                             f"youtube.com is blocked because it's in the {label} category.")

    def test_service_and_fallback_copy(self):
        self.assertEqual(format_block_speech("youtube.com", "daemon_unavailable"),
                         "youtube.com is blocked because Leko couldn't check your rules.")
        self.assertEqual(format_block_speech("youtube.com", "timeout"),
                         "youtube.com is blocked because Leko couldn't check your rules.")
        self.assertEqual(format_block_speech("youtube.com", "", rule={"name": "Work Focus"}),
                         "youtube.com is blocked by your rule called Work Focus.")
        self.assertEqual(format_block_speech("youtube.com", "default_deny"), "youtube.com is blocked.")
        self.assertEqual(format_block_speech("", ""), "This site is blocked.")
        for reason in ("streaming", "default_deny", "unknown_code"):
            text = format_block_speech("youtube.com", reason)
            self.assertNotIn("_", text)
            self.assertNotIn("blocked for blocked", text)


if __name__ == "__main__":
    unittest.main()
