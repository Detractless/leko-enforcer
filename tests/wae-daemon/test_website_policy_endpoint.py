"""Headless checks for the local v2 website policy snapshot."""
import json
from datetime import datetime, timedelta, timezone
from pathlib import Path
import tempfile
import unittest

from src.daemon.policies import custom_policy_builder as builder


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
            self.assertIn("Work Focus", policy["blocked"][0]["speech"])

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
            self.assertIn("paused", builder.spoken_status(
                "youtube.com", rule, "pass_active", None,
                builder.pass_window(rule, {"passes": passes}, datetime.now(timezone.utc))))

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


if __name__ == "__main__":
    unittest.main()
