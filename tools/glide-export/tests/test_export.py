"""Unit tests for offline GLiDE ONNX export disk guard and atomic manifest."""

from __future__ import annotations

from pathlib import Path
from types import SimpleNamespace
import json
import sys
import tempfile
import unittest

EXPORT_DIR = Path(__file__).resolve().parents[1]
if str(EXPORT_DIR) not in sys.path:
    sys.path.insert(0, str(EXPORT_DIR))

import export_glide


class ExportGlideTests(unittest.TestCase):
    def _make_fake_snapshot(self, root: Path) -> Path:
        snap = root / "snapshot"
        snap.mkdir()
        (snap / "tokenizer.json").write_text('{"version": "1.0"}', encoding="utf-8")
        (snap / "decision_config.json").write_text('{"format_version": 1}', encoding="utf-8")
        return snap

    def test_disk_guard_aborts_when_free_space_too_low(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            snap = self._make_fake_snapshot(tmp_path)
            out_dir = tmp_path / "out"
            with self.assertRaises(RuntimeError):
                export_glide.run_export(
                    snap,
                    out_dir,
                    min_free_bytes=1024,
                    disk_usage_fn=lambda _: SimpleNamespace(free=512),
                )

    def test_disk_guard_cleans_fp32_intermediates(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            snap = self._make_fake_snapshot(tmp_path)
            out_dir = tmp_path / "out"

            def fake_fp32(_snap: Path, dest: Path) -> None:
                dest.write_bytes(b"fp32-graph")
                (dest.parent / "model_fp32.onnx.data").write_bytes(b"fp32-ext")

            def fake_fp16(_fp32: Path, dest: Path) -> None:
                dest.write_bytes(b"fp16-graph")

            def fake_int8(_fp32: Path, dest: Path) -> None:
                dest.write_bytes(b"int8-graph")

            result = export_glide.run_export(
                snap,
                out_dir,
                keep_fp32=True,
                min_free_bytes=1024,
                cleanup_threshold_bytes=4096,
                disk_usage_fn=lambda _: SimpleNamespace(free=2048),
                exporter_fn=fake_fp32,
                fp16_fn=fake_fp16,
                int8_fn=fake_int8,
            )
            self.assertFalse((out_dir / "model_fp32.onnx").exists())
            self.assertFalse((out_dir / "model_fp32.onnx.data").exists())
            self.assertTrue((out_dir / "model_fp16.onnx").exists())
            self.assertTrue((out_dir / "model_int8.onnx").exists())
            self.assertIn("model_fp32.onnx", result["removed_intermediates"])
            manifest = json.loads((out_dir / "manifest.json").read_text(encoding="utf-8"))
            self.assertEqual(manifest["format_version"], 1)
            self.assertIn("model_fp16.onnx", manifest["files"])
            self.assertIn("model_int8.onnx", manifest["files"])


if __name__ == "__main__":
    unittest.main()
