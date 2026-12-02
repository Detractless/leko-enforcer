"""Engine selection, stock loading, and mock injection tests."""

import json
import os
import sys
import tempfile
import types
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

from voice.routing.glide.engine import DeterministicDecisionEngine, GlideDecisionEngine, get_engine
from voice.session.turn_context import context

from . import scripted


class EngineTests(unittest.TestCase):
    def setUp(self):
        context.reset_for_tests()

    def tearDown(self):
        context.reset_for_tests()

    def test_deterministic_engine_matches_main_without_model_load(self):
        with patch.dict(os.environ, {"LEKO_DECISION_ENGINE": "deterministic"}):
            engine = get_engine()
            self.assertIsInstance(engine, DeterministicDecisionEngine)
            seen = []

            def fallback(query, state, payload):
                seen.append((query, payload))
                return {"action": "reply", "content": "existing path"}

            with patch.dict(sys.modules, {"glide": None}):
                out = context.route("block reddit", SimpleNamespace(pending=None), "", fallback)
            self.assertEqual(out, {"action": "reply", "content": "existing path"})
            self.assertEqual(seen, [("block reddit", "")])

    def test_stock_model_loaded_from_configured_dir_without_lora(self):
        calls = {}

        class FakeGlide:
            @classmethod
            def from_pretrained(cls, path, **kwargs):
                calls["path"] = path
                calls["kwargs"] = kwargs
                return cls()

            @property
            def device(self):
                return "cpu"

            def decide(self, **request):
                calls["request"] = request
                return {
                    "answers": {
                        "decision": {
                            "choice": "a",
                            "confidence": 0.91,
                            "probabilities": {"a": 0.91, "b": 0.09},
                        }
                    }
                }

        fake_glide = types.ModuleType("glide")
        fake_glide.Glide = FakeGlide
        fake_torch = types.ModuleType("torch")
        fake_torch.bfloat16 = "bfloat16"
        fake_torch.backends = SimpleNamespace(mps=SimpleNamespace(is_available=lambda: False))

        with tempfile.TemporaryDirectory() as folder:
            Path(folder, "config.json").write_text("{}")
            with patch.dict(os.environ, {"LEKO_GLIDE_MODEL_DIR": folder}), patch.dict(
                sys.modules, {"glide": fake_glide, "torch": fake_torch}
            ), patch.object(sys, "path", list(sys.path)):
                engine = GlideDecisionEngine()
                out = engine.decide("question", {"a": "A", "b": "B"})
                self.assertIn(folder, sys.path)
                self.assertEqual(out["predicted"], "a")
                self.assertEqual(calls["path"], folder)
                self.assertNotIn("lora", json.dumps(calls["kwargs"]).lower())
                self.assertEqual(calls["request"]["questions"]["decision"]["instructions"], "question")

    def test_mock_engine_runs_full_turn_without_gpu_or_network(self):
        engine = scripted()
        context.set_decision_engine(engine)
        calls = []

        def fallback(query, state, payload):
            calls.append(query)
            return {"action": "reply", "content": "ok"}

        with patch.dict(sys.modules, {"glide": None}):
            out = context.route("block reddit", SimpleNamespace(pending=None), "", fallback)
        self.assertEqual(out, {"action": "reply", "content": "ok"})
        self.assertEqual(calls, ["block reddit"])
        self.assertTrue(engine.calls)


if __name__ == "__main__":
    unittest.main()
