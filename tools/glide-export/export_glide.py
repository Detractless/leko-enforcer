#!/usr/bin/env python3
"""Offline ONNX exporter for stock fastino/GLiDE-0.4B (FP16 and INT8)."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import sys
import tempfile
from pathlib import Path
from typing import Any, Callable

DEFAULT_SNAPSHOT = Path(
    "~/.cache/huggingface/hub/models--fastino--GLiDE-0.4B/snapshots/"
    "6bda7ab91aeb36dcad6d27828a8871e548c7fc71"
).expanduser()
DEFAULT_OUT_DIR = Path("~/Library/Application Support/Leko/models/glide-0.4b-onnx").expanduser()
MIN_FREE_BYTES_REQUIRED = int(2.8 * 1024 * 1024 * 1024)
CLEANUP_THRESHOLD_BYTES = int(4.0 * 1024 * 1024 * 1024)
FORMAT_VERSION = 1


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def atomic_write_bytes(dest: Path, data: bytes) -> None:
    dest.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(prefix=f".{dest.name}.", dir=str(dest.parent))
    tmp_path = Path(tmp_name)
    try:
        with os.fdopen(fd, "wb") as handle:
            handle.write(data)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(tmp_path, dest)
    except Exception:
        tmp_path.unlink(missing_ok=True)
        raise


def atomic_copy_file(src: Path, dest: Path) -> None:
    dest.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(prefix=f".{dest.name}.", dir=str(dest.parent))
    tmp_path = Path(tmp_name)
    try:
        with src.open("rb") as reader, os.fdopen(fd, "wb") as writer:
            shutil.copyfileobj(reader, writer, length=1 << 20)
            writer.flush()
            os.fsync(writer.fileno())
        os.replace(tmp_path, dest)
    except Exception:
        tmp_path.unlink(missing_ok=True)
        raise


def check_disk_headroom(
    target_dir: Path,
    min_free_bytes: int = MIN_FREE_BYTES_REQUIRED,
    disk_usage_fn: Callable[[Path], Any] = shutil.disk_usage,
) -> int:
    target_dir.mkdir(parents=True, exist_ok=True)
    free = int(disk_usage_fn(target_dir).free)
    if free < min_free_bytes:
        gib = free / (1024 ** 3)
        req_gib = min_free_bytes / (1024 ** 3)
        raise RuntimeError(
            f"Insufficient disk space in {target_dir}: {gib:.2f} GiB free, need >= {req_gib:.2f} GiB"
        )
    return free


def remove_fp32_intermediates(work_dir: Path) -> list[str]:
    removed: list[str] = []
    for name in ("model_fp32.onnx", "model_fp32.onnx.data", "model_fp32-inferred.onnx"):
        candidate = work_dir / name
        if candidate.exists():
            candidate.unlink()
            removed.append(name)
    for extra in work_dir.glob("*.fp32.tmp*"):
        if extra.is_file():
            extra.unlink()
            removed.append(extra.name)
    return removed


def build_wrapper_module(snapshot_dir: Path):
    import torch
    from safetensors import safe_open
    from safetensors.torch import load_file
    from transformers import AutoConfig
    from transformers.models.modernbert.modeling_modernbert import ModernBertModel

    cfg = AutoConfig.from_pretrained(str(snapshot_dir))
    cfg._attn_implementation = "eager"
    model = ModernBertModel(cfg)
    readout = torch.nn.Linear(cfg.hidden_size, 255, bias=False)

    with (snapshot_dir / "model.safetensors.index.json").open(encoding="utf-8") as handle:
        files = sorted(set(json.load(handle)["weight_map"].values()))
    handles = {name: safe_open(str(snapshot_dir / name), framework="pt", device="cpu") for name in files}
    where = {k: name for name, h in handles.items() for k in h.keys()}

    with torch.no_grad():
        for name, param in model.named_parameters():
            key = f"model.{name}"
            if key not in where:
                raise RuntimeError(f"Missing encoder tensor: {key}")
            param.copy_(handles[where[key]].get_tensor(key).to(dtype=torch.float32))
        readout_w = load_file(str(snapshot_dir / "readout.safetensors"))["weight"].to(dtype=torch.float32)
        readout.weight.copy_(readout_w)

    class GlideEncoderOnnx(torch.nn.Module):
        def __init__(self, enc, head):
            super().__init__()
            self.enc = enc
            self.head = head

        def forward(self, input_ids: torch.Tensor, attention_mask: torch.Tensor) -> torch.Tensor:
            pos = (attention_mask.long().cumsum(-1) - 1).clamp(min=0)
            hidden = self.enc(
                input_ids=input_ids,
                attention_mask=attention_mask,
                position_ids=pos,
            ).last_hidden_state
            pooled = hidden[:, -2, :]
            return self.head(pooled)

    wrapper = GlideEncoderOnnx(model, readout).eval()
    for param in wrapper.parameters():
        param.requires_grad_(False)
    return wrapper


def export_fp32_onnx(snapshot_dir: Path, fp32_path: Path) -> None:
    import torch

    wrapper = build_wrapper_module(snapshot_dir)
    dummy_ids = torch.tensor([[50281, 100, 200, 300, 50282]], dtype=torch.long)
    dummy_mask = torch.ones_like(dummy_ids, dtype=torch.long)

    fd, tmp_name = tempfile.mkstemp(prefix=".fp32.", suffix=".onnx", dir=str(fp32_path.parent))
    os.close(fd)
    tmp_path = Path(tmp_name)
    try:
        with torch.no_grad():
            torch.onnx.export(
                wrapper,
                (dummy_ids, dummy_mask),
                str(tmp_path),
                input_names=["input_ids", "attention_mask"],
                output_names=["logits"],
                dynamic_axes={
                    "input_ids": {0: "batch", 1: "seq"},
                    "attention_mask": {0: "batch", 1: "seq"},
                    "logits": {0: "batch"},
                },
                opset_version=17,
                do_constant_folding=True,
                dynamo=False,
            )
        os.replace(tmp_path, fp32_path)
    except Exception:
        tmp_path.unlink(missing_ok=True)
        raise


def convert_fp16(fp32_path: Path, fp16_path: Path) -> None:
    import onnx
    from onnxruntime.transformers import float16 as ort_fp16

    model = onnx.load(str(fp32_path))
    model_fp16 = ort_fp16.convert_float_to_float16(
        model,
        keep_io_types=True,
        disable_shape_infer=True,
    )
    fd, tmp_name = tempfile.mkstemp(prefix=".fp16.", suffix=".onnx", dir=str(fp16_path.parent))
    os.close(fd)
    tmp_path = Path(tmp_name)
    try:
        onnx.save(model_fp16, str(tmp_path))
        os.replace(tmp_path, fp16_path)
    except Exception:
        tmp_path.unlink(missing_ok=True)
        raise


def convert_int8(fp32_path: Path, int8_path: Path) -> None:
    import onnx
    import onnxruntime.quantization.base_quantizer as bq
    import onnxruntime.quantization.onnx_quantizer as oq
    import onnxruntime.quantization.quant_utils as qu
    from onnxruntime.quantization.onnx_quantizer import ONNXQuantizer
    from onnxruntime.quantization.quant_utils import QuantType, QuantizationMode, update_opset_version

    qu.save_and_reload_model_with_shape_infer = lambda x: x
    bq.save_and_reload_model_with_shape_infer = lambda x: x
    oq.save_and_reload_model_with_shape_infer = lambda x: x

    model = update_opset_version(onnx.load(str(fp32_path)), QuantType.QInt8)
    quantizer = ONNXQuantizer(
        model,
        False,
        False,
        QuantizationMode.IntegerOps,
        False,
        QuantType.QInt8,
        QuantType.QUInt8,
        None,
        [],
        [],
        ["MatMul", "Gemm"],
        {
            "MatMulConstBOnly": True,
            "DisableShapeInference": True,
            "DefaultTensorType": onnx.TensorProto.FLOAT,
        },
    )
    quantizer.quantize_model()
    fd, tmp_name = tempfile.mkstemp(prefix=".int8.", suffix=".onnx", dir=str(int8_path.parent))
    os.close(fd)
    tmp_path = Path(tmp_name)
    try:
        quantizer.model.save_model_to_file(str(tmp_path), use_external_data_format=False)
        os.replace(tmp_path, int8_path)
    except Exception:
        tmp_path.unlink(missing_ok=True)
        raise


def write_manifest(out_dir: Path, snapshot_dir: Path, variant_files: dict[str, Path]) -> Path:
    files_meta = {}
    for key, path in sorted(variant_files.items()):
        if path.exists():
            files_meta[path.name] = {
                "role": key,
                "bytes": path.stat().st_size,
                "sha256": sha256_file(path),
            }
    manifest = {
        "format_version": FORMAT_VERSION,
        "source_snapshot": str(snapshot_dir),
        "model_name": "glide-0.4b",
        "files": files_meta,
    }
    manifest_path = out_dir / "manifest.json"
    atomic_write_bytes(manifest_path, (json.dumps(manifest, indent=2) + "\n").encode("utf-8"))
    return manifest_path


def run_export(
    snapshot_dir: Path,
    out_dir: Path,
    *,
    variants: tuple[str, ...] = ("fp16", "int8"),
    keep_fp32: bool = False,
    min_free_bytes: int = MIN_FREE_BYTES_REQUIRED,
    cleanup_threshold_bytes: int = CLEANUP_THRESHOLD_BYTES,
    disk_usage_fn: Callable[[Path], Any] = shutil.disk_usage,
    exporter_fn: Callable[[Path, Path], None] = export_fp32_onnx,
    fp16_fn: Callable[[Path, Path], None] = convert_fp16,
    int8_fn: Callable[[Path, Path], None] = convert_int8,
) -> dict[str, Any]:
    if not snapshot_dir.is_dir():
        raise FileNotFoundError(f"GLiDE snapshot directory not found: {snapshot_dir}")
    check_disk_headroom(out_dir, min_free_bytes=min_free_bytes, disk_usage_fn=disk_usage_fn)

    fp32_path = out_dir / "model_fp32.onnx"
    fp16_path = out_dir / "model_fp16.onnx"
    int8_path = out_dir / "model_int8.onnx"
    written: dict[str, Path] = {}

    try:
        exporter_fn(snapshot_dir, fp32_path)
        if "fp16" in variants:
            fp16_fn(fp32_path, fp16_path)
            written["fp16"] = fp16_path
        if "int8" in variants:
            int8_fn(fp32_path, int8_path)
            written["int8"] = int8_path
    finally:
        free_after = int(disk_usage_fn(out_dir).free)
        if not keep_fp32 or free_after < cleanup_threshold_bytes:
            removed = remove_fp32_intermediates(out_dir)
        else:
            removed = []
            if fp32_path.exists():
                written["fp32"] = fp32_path

    for filename, role in (("tokenizer.json", "tokenizer"), ("decision_config.json", "decision_config")):
        src = snapshot_dir / filename
        if not src.is_file():
            raise FileNotFoundError(f"Required snapshot file missing: {src}")
        dest = out_dir / filename
        atomic_copy_file(src, dest)
        written[role] = dest

    manifest_path = write_manifest(out_dir, snapshot_dir, written)
    return {
        "out_dir": str(out_dir),
        "variants": sorted(k for k in written if k in ("fp16", "int8", "fp32")),
        "removed_intermediates": removed,
        "manifest": str(manifest_path),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Export stock GLiDE-0.4B to FP16 and INT8 ONNX.")
    parser.add_argument("--snapshot", type=Path, default=DEFAULT_SNAPSHOT)
    parser.add_argument("--out-dir", type=Path, default=DEFAULT_OUT_DIR)
    parser.add_argument("--variants", nargs="+", choices=("fp16", "int8"), default=["fp16", "int8"])
    parser.add_argument("--keep-fp32", action="store_true")
    args = parser.parse_args(argv)
    try:
        summary = run_export(args.snapshot, args.out_dir, variants=tuple(args.variants), keep_fp32=args.keep_fp32)
    except Exception as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
