#!/usr/bin/env python3
"""Pack GLiDE-0.4B BF16 safetensors into 16 KiB-aligned FP16 .glidem file."""

from __future__ import annotations

import argparse
import hashlib
import json
import struct
from pathlib import Path

import numpy as np
import torch
from safetensors import safe_open

PAGE_ALIGN = 16384
TENSOR_ALIGN = 256
MAGIC = b"GLIDEM01"

DEFAULT_SNAPSHOT = Path(
    "~/.cache/huggingface/hub/models--fastino--GLiDE-0.4B/snapshots/"
    "6bda7ab91aeb36dcad6d27828a8871e548c7fc71"
).expanduser()
DEFAULT_OUT = Path("/Users/calibro/.t3/scratch/leko-glide-msi/weights/glide-0.4b-fp16.glidem")

KIND_TOK_EMB = 0
KIND_EMB_NORM = 1
KIND_ATTN_NORM = 2
KIND_WQKV = 3
KIND_WO = 4
KIND_MLP_NORM = 5
KIND_WI = 6
KIND_MLP_WO = 7
KIND_FINAL_NORM = 8
KIND_READOUT = 9


def align_up(value: int, align: int) -> int:
    return ((value + align - 1) // align) * align


def ordered_tensor_specs(num_layers: int) -> list[tuple[str, int, int, str]]:
    specs: list[tuple[str, int, int, str]] = [
        ("model.embeddings.tok_embeddings.weight", -1, KIND_TOK_EMB, "model"),
        ("model.embeddings.norm.weight", -1, KIND_EMB_NORM, "model"),
    ]
    for layer in range(num_layers):
        if layer > 0:
            specs.append((f"model.layers.{layer}.attn_norm.weight", layer, KIND_ATTN_NORM, "model"))
        specs.extend([
            (f"model.layers.{layer}.attn.Wqkv.weight", layer, KIND_WQKV, "model"),
            (f"model.layers.{layer}.attn.Wo.weight", layer, KIND_WO, "model"),
            (f"model.layers.{layer}.mlp_norm.weight", layer, KIND_MLP_NORM, "model"),
            (f"model.layers.{layer}.mlp.Wi.weight", layer, KIND_WI, "model"),
            (f"model.layers.{layer}.mlp.Wo.weight", layer, KIND_MLP_WO, "model"),
        ])
    specs.append(("model.final_norm.weight", -1, KIND_FINAL_NORM, "model"))
    specs.append(("weight", -1, KIND_READOUT, "readout"))
    return specs


def load_lora_deltas(lora_dir: Path | None) -> tuple[dict[str, tuple[torch.Tensor, torch.Tensor]], float]:
    if lora_dir is None:
        return {}, 1.0
    cfg = json.loads((lora_dir / "adapter_config.json").read_text(encoding="utf-8"))
    scale = float(cfg["lora_alpha"]) / float(cfg["r"])
    st = safe_open(str(lora_dir / "adapter_model.safetensors"), framework="pt", device="cpu")
    pairs: dict[str, list[torch.Tensor | None]] = {}
    for key in st.keys():
        for suffix, idx in ((".lora_A.weight", 0), (".lora_B.weight", 1)):
            if key.endswith(suffix):
                base_key = key[: -len(suffix)].removeprefix("base_model.model.") + ".weight"
                pairs.setdefault(base_key, [None, None])[idx] = st.get_tensor(key).to(dtype=torch.float32)
    merged = {k: (v[0], v[1]) for k, v in pairs.items() if v[0] is not None and v[1] is not None}
    return merged, scale


def pack_weights(snapshot_dir: Path, out_path: Path, lora_dir: Path | None = None) -> dict:
    cfg = json.loads((snapshot_dir / "config.json").read_text(encoding="utf-8"))
    num_layers = int(cfg["num_hidden_layers"])
    specs = ordered_tensor_specs(num_layers)

    model_st = safe_open(str(snapshot_dir / "model-00001-of-00001.safetensors"), framework="pt", device="cpu")
    readout_st = safe_open(str(snapshot_dir / "readout.safetensors"), framework="pt", device="cpu")
    lora_deltas, lora_scale = load_lora_deltas(lora_dir)

    toc_entries: list[tuple[int, int, int, int, int]] = []
    chunks: list[bytes] = []
    cursor = 0
    max_abs_val = 0.0

    for name, layer_idx, kind, source in specs:
        handle = model_st if source == "model" else readout_st
        tensor = handle.get_tensor(name).to(dtype=torch.float32)
        if name in lora_deltas:
            lora_a, lora_b = lora_deltas[name]
            tensor = tensor + lora_scale * (lora_b @ lora_a)
        if not torch.isfinite(tensor).all():
            raise ValueError(f"Non-finite values in {name}")
        cur_max = float(tensor.abs().max().item())
        max_abs_val = max(max_abs_val, cur_max)
        if cur_max >= 65504.0:
            raise ValueError(f"FP16 overflow in {name}: max_abs={cur_max}")

        fp16_np = tensor.to(dtype=torch.float16).contiguous().numpy()
        if not np.isfinite(fp16_np).all():
            raise ValueError(f"Non-finite FP16 values after cast in {name}")

        shape = fp16_np.shape
        rows = int(shape[0])
        cols = int(shape[1]) if len(shape) > 1 else 1
        raw = fp16_np.tobytes(order="C")

        aligned_cursor = align_up(cursor, TENSOR_ALIGN)
        if aligned_cursor > cursor:
            chunks.append(b"\x00" * (aligned_cursor - cursor))
            cursor = aligned_cursor

        toc_entries.append((layer_idx, kind, rows, cols, cursor))
        chunks.append(raw)
        cursor += len(raw)

    payload_bytes = align_up(cursor, PAGE_ALIGN)
    if payload_bytes > cursor:
        chunks.append(b"\x00" * (payload_bytes - cursor))

    total_file_bytes = PAGE_ALIGN + payload_bytes
    header = bytearray(PAGE_ALIGN)
    struct.pack_into(
        "<8sIIIIIIIIIIffQQII",
        header,
        0,
        MAGIC,
        1,
        1,  # dtype=1 (fp16)
        num_layers,
        int(cfg["hidden_size"]),
        int(cfg["num_attention_heads"]),
        int(cfg["intermediate_size"]),
        int(cfg["vocab_size"]),
        255,
        int(cfg["global_attn_every_n_layers"]),
        int(cfg["local_attention"]),
        float(cfg["norm_eps"]),
        float(cfg["global_rope_theta"]),
        payload_bytes,
        total_file_bytes,
        len(toc_entries),
        0,
    )

    toc_offset = 80
    for idx, (layer_idx, kind, rows, cols, rel_offset) in enumerate(toc_entries):
        struct.pack_into("<iIIIQ", header, toc_offset + idx * 24, layer_idx, kind, rows, cols, rel_offset)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    digest = hashlib.sha256()
    with out_path.open("wb") as f:
        f.write(header)
        digest.update(header)
        for chunk in chunks:
            f.write(chunk)
            digest.update(chunk)

    meta = {
        "path": str(out_path),
        "num_tensors": len(toc_entries),
        "payload_bytes": payload_bytes,
        "total_file_bytes": total_file_bytes,
        "page_align": PAGE_ALIGN,
        "tensor_align": TENSOR_ALIGN,
        "max_abs_weight": max_abs_val,
        "sha256": digest.hexdigest(),
    }
    (out_path.parent / "glide-0.4b-fp16.meta.json").write_text(
        json.dumps(meta, indent=2) + "\n", encoding="utf-8"
    )
    return meta


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--snapshot", type=Path, default=DEFAULT_SNAPSHOT)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--lora-dir", type=Path, default=None)
    args = parser.parse_args()
    meta = pack_weights(args.snapshot, args.out, args.lora_dir)
    print(json.dumps(meta, indent=2))


if __name__ == "__main__":
    main()
