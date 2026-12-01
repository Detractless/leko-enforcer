"""Tests for lazy Parakeet retries while retaining the Kroko first pass."""
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

from voice.stt.parakeet_fallback import (
    ParakeetRecognizer,
    create_lifecycle,
    default_model_dir,
    maybe_retry_with_parakeet,
    retry_with_parakeet,
    transcript_looks_glitched,
)


class ParakeetFallbackTests(unittest.TestCase):
    def test_default_path_is_configurable_without_loading_model(self):
        configured = default_model_dir({"LEKO_PARAKEET_MODEL_DIR": "~/models/parakeet"})
        self.assertEqual(configured, Path("~/models/parakeet").expanduser())
        with patch("voice.stt.parakeet_fallback.platform.system", return_value="Linux"):
            self.assertEqual(
                default_model_dir({"XDG_DATA_HOME": "/tmp/leko-data"}),
                Path("/tmp/leko-data/Leko/models/parakeet-tdt-0.6b-v2-int8"),
            )
        lifecycle = create_lifecycle({"LEKO_PARAKEET_MODEL_DIR": "/not/installed"})
        self.assertFalse(lifecycle.is_loaded())

    def test_normal_first_pass_does_not_call_fallback(self):
        fallback = Mock(return_value="Corrected transcript")
        primary = "Block reddit.com for 30 minutes"
        result = maybe_retry_with_parakeet(
            [0.1],
            primary,
            fallback=fallback,
            auto_retry=True,
        )
        self.assertEqual(result, primary)
        fallback.assert_not_called()

    def test_glitch_retries_and_normalizes_fallback_result(self):
        fallback = Mock(return_value="block reddit.com for thirty minutes")
        result = maybe_retry_with_parakeet(
            [0.1],
            "uh uh uh uh uh uh",
            fallback=fallback,
            auto_retry=True,
        )
        self.assertEqual(result, "Block reddit.com for 30 minutes")
        fallback.assert_called_once_with([0.1])

    def test_explicit_retry_uses_fallback_even_without_auto_mode(self):
        fallback = Mock(return_value="block reddit.com for thirty minutes")
        result = maybe_retry_with_parakeet(
            [0.1],
            "Block reddit.com for 30 minutes",
            force=True,
            auto_retry=False,
            fallback=fallback,
        )
        self.assertEqual(result, "Block reddit.com for 30 minutes")
        fallback.assert_called_once()

    def test_fallback_failure_keeps_first_pass_and_logs(self):
        fallback = Mock(side_effect=FileNotFoundError("model not installed"))
        with self.assertLogs("voice.stt.parakeet_fallback", level="ERROR"):
            result = maybe_retry_with_parakeet(
                [0.1],
                "first pass",
                force=True,
                fallback=fallback,
            )
        self.assertEqual(result, "first pass")

    def test_missing_model_is_reported_before_sherpa_is_imported(self):
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaisesRegex(FileNotFoundError, "encoder.int8.onnx"):
                ParakeetRecognizer(Path(directory))

    def test_requested_model_unloads_by_default_but_can_be_kept_loaded(self):
        lifecycle = Mock()
        lifecycle.get_model.return_value.generate.return_value = "hello there"
        with patch("voice.stt.parakeet_fallback._get_lifecycle", return_value=lifecycle):
            with patch.dict("os.environ", {"LEKO_PARAKEET_KEEP_LOADED": "0"}):
                self.assertEqual(retry_with_parakeet([0.1]), "Hello there")
            lifecycle.unload.assert_called_once_with()
            lifecycle.reset_mock()
            lifecycle.get_model.return_value.generate.return_value = "hello again"
            with patch.dict("os.environ", {"LEKO_PARAKEET_KEEP_LOADED": "1"}):
                self.assertEqual(retry_with_parakeet([0.1]), "Hello again")
            lifecycle.unload.assert_not_called()

    def test_glitch_detector_does_not_flag_normal_text(self):
        self.assertFalse(transcript_looks_glitched("Please block Reddit for thirty minutes."))
        self.assertTrue(transcript_looks_glitched("uh uh uh uh uh uh"))


if __name__ == "__main__":
    unittest.main()
