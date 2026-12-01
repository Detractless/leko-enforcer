"""Deterministic checks for the speech-first blocked page handoff."""
import ast
import json
import os
from pathlib import Path
import tempfile
import threading
import time
import unittest
import urllib.parse
import uuid
from datetime import datetime, timezone

ROOT = Path(__file__).resolve().parents[3]
SERVER = ROOT / "src/daemon/server.py"
BLOCKED_HTML = ROOT / "src/blocker-extension/ui/blocked.html"


def load_handoff():
    tree = ast.parse(SERVER.read_text(encoding="utf-8"))
    names = {"SUPPORT", "HANDOFF_PATH", "RULES_PATH", "_handoff_lock", "_last_handoff"}
    keep = []
    for node in tree.body:
        if isinstance(node, ast.Import):
            keep.append(node)
        elif isinstance(node, ast.ImportFrom) and not node.level:
            keep.append(node)
        elif isinstance(node, ast.Assign) and any(
            isinstance(target, ast.Name) and target.id in names for target in node.targets
        ):
            keep.append(node)
        elif isinstance(node, ast.FunctionDef) and node.name in (
            "clean_text", "domain_root", "rule_reason", "emit_block_handoff"
        ):
            keep.append(node)
    namespace = {
        "json": json, "os": os, "Path": Path, "threading": threading, "time": time,
        "urllib": urllib, "uuid": uuid, "datetime": datetime, "timezone": timezone,
    }
    exec(compile(ast.Module(body=keep, type_ignores=[]), str(SERVER), "exec"), namespace)
    return namespace


class BlockedPageTests(unittest.TestCase):
    def test_block_event_carries_domain_reason_and_cooldown(self):
        # block event carries domain reason and cooldown
        handoff = load_handoff()
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder) / "block-handoff.json"
            handoff["HANDOFF_PATH"] = target
            handoff["_last_handoff"] = 0.0
            first = handoff["emit_block_handoff"]("https://www.Example.com/path", "Focus rule", now=1000)
            self.assertEqual(first["event"], "block_handoff")
            self.assertEqual(first["domain"], "example.com")
            self.assertEqual(first["reason"], "Focus rule")
            self.assertTrue(first["id"])
            self.assertEqual(json.loads(target.read_text()), first)
            self.assertIsNone(handoff["emit_block_handoff"]("https://example.com", "again", now=1001))
            self.assertEqual(json.loads(target.read_text()), first)
            later = handoff["emit_block_handoff"]("https://example.com", "later", now=1005)
            self.assertNotEqual(later["id"], first["id"])
            self.assertEqual(list(target.parent.glob("*.tmp")), [])

    def test_domain_rule_reason_reaches_pill_card_but_never_the_page(self):
        # domain rule reason reaches pill card but never the page
        print("domain rule reason reaches pill card but never the page")
        handoff = load_handoff()
        with tempfile.TemporaryDirectory() as folder:
            rules = Path(folder) / "rules.json"
            rules.write_text(json.dumps({"version": 1, "rules": [{
                "target": {"kind": "specific_websites", "sites": ["example.com"]},
                "label": "Focus rule"
            }]}), encoding="utf-8")
            handoff["RULES_PATH"] = rules
            self.assertEqual(handoff["rule_reason"]("https://example.com/x"), "Focus rule")
            handoff["HANDOFF_PATH"] = Path(folder) / "handoff.json"
            handoff["_last_handoff"] = 0.0
            event = handoff["emit_block_handoff"]("https://example.com/x", now=1000)
            self.assertEqual(event["reason"], "Focus rule")
        html = BLOCKED_HTML.read_text(encoding="utf-8").lower()
        self.assertNotIn("example.com", html)
        self.assertNotIn("reason", html)
        self.assertNotIn("<button", html)

    def test_bridge_consumes_one_handoff_event(self):
        from voice.core import ui_bridge
        events = []
        bridge = ui_bridge.UIPipelineBridge(event_sink=events.append)
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder) / "block-handoff.json"
            target.write_text(json.dumps({
                "version": 1, "event": "block_handoff", "domain": "example.com",
                "reason": "Focus rule", "at": "2026-01-01T00:00:00Z", "id": "one"
            }), encoding="utf-8")
            original = ui_bridge.BLOCK_HANDOFF
            ui_bridge.BLOCK_HANDOFF = target
            try:
                event = bridge._consume_block_handoff()
                self.assertEqual(event["domain"], "example.com")
                self.assertFalse(target.exists())
                self.assertIsNone(bridge._consume_block_handoff())
            finally:
                ui_bridge.BLOCK_HANDOFF = original
        self.assertEqual(events, [])

    def test_runtime_watcher_speaks_audio_for_a_handoff(self):
        from voice.session import runtime
        event = {"event": "block_handoff", "domain": "example.com", "reason": "Focus rule", "id": "one"}
        shown, spoken, levels = [], [], []

        class Bridge:
            def __init__(self):
                self.first = True

            def _consume_block_handoff(self):
                if self.first:
                    self.first = False
                    return event
                return None

            def emit_reply_card(self, text):
                shown.append(text)

            def emit_speaking(self, text, **kwargs):
                spoken.append((text, kwargs))

            def emit_rms_level(self, rms, ceiling=None):
                levels.append((rms, ceiling))

        controller = runtime.RuntimeController.__new__(runtime.RuntimeController)
        controller.bridge = Bridge()
        controller.shutdown = threading.Event()
        controller.worker = type('Worker', (), {'is_superseded': lambda self, seq: False})()
        controller.submit_response = lambda fn: fn(1)

        def fake_speak(text, **kwargs):
            spoken.append((text, kwargs))
            kwargs["playback_event_sink"]({"status": "started", "expected_duration_seconds": 1.2,
                                           "word_timings_ms": [100, 300], "reveal_mode": "word"})
            kwargs["on_audio_level"](0.4)
            controller.shutdown.set()

        original = runtime.voice.speak
        runtime.voice.speak = fake_speak
        try:
            controller._watch_block_handoff()
        finally:
            runtime.voice.speak = original
        self.assertEqual(len(shown), 1)
        self.assertIn("example.com", shown[0])
        self.assertEqual(len(spoken), 2)
        self.assertEqual(spoken[1][1]["duration_ms"], 1200)
        self.assertEqual(levels, [(0.4, 0.06)])

    def test_runtime_watcher_hides_card_until_audio_starts(self):
        from voice.session import runtime
        event = {"event": "block_handoff", "domain": "example.com", "reason": "Focus rule", "id": "two"}
        shown = []

        class Bridge:
            def __init__(self):
                self.first = True

            def _consume_block_handoff(self):
                if self.first:
                    self.first = False
                    return event
                return None

            def emit_reply_card(self, text):
                shown.append(text)

            def emit_speaking(self, text, **kwargs):
                pass

            def emit_rms_level(self, rms, ceiling=None):
                pass

        controller = runtime.RuntimeController.__new__(runtime.RuntimeController)
        controller.bridge = Bridge()
        controller.shutdown = threading.Event()
        controller.worker = type('Worker', (), {'is_superseded': lambda self, seq: False})()
        controller.submit_response = lambda fn: fn(1)

        def silent_speak(text, **kwargs):
            controller.shutdown.set()

        original = runtime.voice.speak
        runtime.voice.speak = silent_speak
        try:
            controller._watch_block_handoff()
        finally:
            runtime.voice.speak = original
        self.assertEqual(shown, [])

    def test_v2_status_reaches_the_spoken_handoff(self):
        print("v2 status reaches the spoken handoff")
        runtime = (ROOT / "voice/session/runtime.py").read_text(encoding="utf-8")
        self.assertIn('data.get("speech")', runtime)
        server = (ROOT / "src/daemon/server.py").read_text(encoding="utf-8")
        self.assertIn('/api/block-handoff', server)
        self.assertIn('"speech": clean_text(speech, 300)', server)

    def test_only_blocker_extension_and_approved_daemon_hook_hashes_changed(self):
        # only blocker extension and approved daemon hook hashes changed
        print("only blocker extension and approved daemon hook hashes changed")
        from tests.python.cli.test_native_passes import protected_digest
        count, digest = protected_digest()
        self.assertEqual(count, 72)
        self.assertEqual(digest, "5abacac3800daaeefc7a1929bdda43b64f13536ac8d32cac407baaf7abaea895")

    def test_planned_test_layout_stays_within_directory_caps(self):
        # planned test layout stays within directory caps
        print("planned test layout stays within directory caps")
        for relative in ("src/blocker-extension", "tests/js", "tests/ui", "tests/python/cli"):
            folder = ROOT / relative
            count = sum(1 for item in folder.iterdir() if item.name != "__pycache__")
            self.assertLessEqual(count, 8, relative)

    def test_block_handoff_and_spoken_copy_stay_verified(self):
        print("block handoff and spoken copy stay verified")
        runtime = (ROOT / "voice/session/runtime.py").read_text(encoding="utf-8")
        self.assertLessEqual(len(runtime.splitlines()), 349)
        self.assertIn('_watch_block_handoff', runtime)
        self.assertIn('on_audio_level=lambda rms', runtime)
        server = (ROOT / "src/daemon/server.py").read_text(encoding="utf-8")
        self.assertIn('/api/block-handoff', server)

    def test_display_site_accepts_full_urls(self):
        print("display site accepts full urls")
        from src.daemon.policies.custom_policy_builder import display_site
        self.assertEqual(display_site("https://tubitv.com/movies"), "tubitv.com")
        self.assertEqual(display_site("example.com"), "example.com")
        self.assertEqual(display_site(""), "This site")


if __name__ == "__main__":
    unittest.main()
