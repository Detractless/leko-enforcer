#!/usr/bin/env python3
"""Compare PyTorch BF16 GLiDE-0.4B against exported ONNX FP16 and INT8 variants."""

from __future__ import annotations

import argparse
import json
import os
import resource
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

DEFAULT_SNAPSHOT = Path(
    "~/.cache/huggingface/hub/models--fastino--GLiDE-0.4B/snapshots/"
    "6bda7ab91aeb36dcad6d27828a8871e548c7fc71"
).expanduser()
DEFAULT_ONNX_DIR = Path("~/Library/Application Support/Leko/models/glide-0.4b-onnx").expanduser()

PARITY_CASES = [
    {
        "type": "choice",
        "state": "User: Can you block YouTube until 5?",
        "instructions": "Which broad outcome best matches the user's request?",
        "options": [
            ["change_state", "The user is asking to make, alter, remove, or temporarily bypass a blocking setting."],
            ["inspect_state", "The user is asking to view or check current rules, limits, blocks, or passes."],
            ["conversation_or_help", "The user wants an explanation, capability information, coaching, or general conversation."],
        ],
    },
    {
        "type": "choice",
        "state": "User: Show me my time limits.",
        "instructions": "Which broad outcome best matches the user's request?",
        "options": [
            ["change_state", "The user is asking to make, alter, remove, or temporarily bypass a blocking setting."],
            ["inspect_state", "The user is asking to view or check current rules, limits, blocks, or passes."],
            ["conversation_or_help", "The user wants an explanation, capability information, coaching, or general conversation."],
        ],
    },
    {
        "type": "choice",
        "state": "User: Give me a ten-minute pass for the video site - wait actually yes - no, I shouldn't, leave it blocked.",
        "instructions": "Ignore earlier requests the speaker took back. Judge only the clean final request after the last self-correction. Is the final intent to cancel/keep things unchanged, make a change, or ask for read-only information/talk?",
        "options": [
            ["final_abort_or_keep_as_is", "Their final decision is to cancel, back out, abort the request, or leave things blocked/unchanged."],
            ["final_wants_change", "Their final decision at the end is to actively make a change."],
            ["final_wants_info_or_talk", "They cancelled an action or changed direction and their final decision at the end is to ask a read-only question or talk."],
        ],
    },
    {
        "type": "noul",
        "state": "[Watch Movies Online | netflix.com] Netflix is a subscription streaming service for watching TV episodes and full movies.",
        "instructions": "Is this page specifically about watching movies, films, television series, or full video episodes, excluding radio talk shows, audio podcasts, music albums, and general discussions?",
    },
    {
        "type": "noul",
        "state": "[Wikipedia | en.wikipedia.org] Wikipedia is a free online encyclopedia created and edited by volunteers.",
        "instructions": "Is this page specifically about watching movies, films, television series, or full video episodes, excluding radio talk shows, audio podcasts, music albums, and general discussions?",
    },
]


def load_pytorch_reference(snapshot_dir: Path, cases: list[dict[str, Any]]) -> list[dict[str, Any]]:
    if str(snapshot_dir) not in sys.path:
        sys.path.insert(0, str(snapshot_dir))
    import torch
    from glide.model import Glide

    device = "mps" if torch.backends.mps.is_available() else "cpu"
    model = Glide.from_pretrained(str(snapshot_dir), device=device, dtype=torch.float32, vision=False)
    refs: list[dict[str, Any]] = []
    for case in cases:
        if case["type"] == "choice":
            q = {
                "q": {
                    "type": "choice",
                    "instructions": case["instructions"],
                    "criteria": {k: v for k, v in case["options"]},
                }
            }
            ans = model.decide(case["state"], q)["answers"]["q"]
            refs.append({**case, "predicted": ans["choice"], "probabilities": ans["probabilities"]})
        else:
            q = {"q": {"type": "noul", "instructions": case["instructions"]}}
            ans = model.decide(case["state"], q)["answers"]["q"]
            refs.append({**case, "noul": ans["noul"]})
    del model
    return refs


def score_onnx_variant(
    onnx_path: Path,
    snapshot_dir: Path,
    refs: list[dict[str, Any]],
    provider: str = "CPUExecutionProvider",
) -> dict[str, Any]:
    if str(snapshot_dir) not in sys.path:
        sys.path.insert(0, str(snapshot_dir))
    import math
    import numpy as np
    import onnxruntime as ort
    from glide.prompt import Prompter, options_for
    from transformers import AutoTokenizer

    with (snapshot_dir / "decision_config.json").open(encoding="utf-8") as handle:
        cfg = json.load(handle)
    render_tok = AutoTokenizer.from_pretrained(str(snapshot_dir / "render_tokenizer"))
    enc_tok = AutoTokenizer.from_pretrained(str(snapshot_dir))
    prompter = Prompter(render_tok, cfg["codes"])
    cls_id, sep_id = enc_tok.cls_token_id, enc_tok.sep_token_id

    t0 = time.perf_counter()
    sess = ort.InferenceSession(str(onnx_path), providers=[provider])
    load_ms = (time.perf_counter() - t0) * 1000.0

    max_prob_diff = 0.0
    mismatches = 0
    latencies: list[float] = []
    for ref in refs:
        q = (
            {"type": "choice", "instructions": ref["instructions"], "criteria": {k: v for k, v in ref["options"]}}
            if ref["type"] == "choice"
            else {"type": "noul", "instructions": ref["instructions"]}
        )
        opts = options_for(q)
        prompt = prompter.text(ref["state"], q, opts)
        ids = [cls_id] + enc_tok(prompt, add_special_tokens=False)["input_ids"] + [sep_id]
        arr_ids = np.array([ids], dtype=np.int64)
        arr_mask = np.ones_like(arr_ids, dtype=np.int64)
        t_inf = time.perf_counter()
        logits = sess.run(None, {"input_ids": arr_ids, "attention_mask": arr_mask})[0][0]
        latencies.append((time.perf_counter() - t_inf) * 1000.0)

        n = len(opts)
        vals = [float(x) / float(cfg.get("temperature", 1.0)) for x in logits[:n]]
        m = max(vals)
        exps = [math.exp(v - m) for v in vals]
        z = sum(exps)
        probs = [e / z for e in exps]
        if ref["type"] == "choice":
            pred_idx = max(range(n), key=lambda i: probs[i])
            pred_label = opts[pred_idx][0]
            if pred_label != ref["predicted"]:
                mismatches += 1
            for (k, _), p in zip(opts, probs):
                max_prob_diff = max(max_prob_diff, abs(p - ref["probabilities"][k]))
        else:
            max_prob_diff = max(max_prob_diff, abs(probs[0] - ref["noul"]))
            if (probs[0] >= 0.5) != (ref["noul"] >= 0.5):
                mismatches += 1

    del sess
    rss_mb = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / (1024 * 1024)
    return {
        "file": onnx_path.name,
        "bytes": onnx_path.stat().st_size,
        "provider": provider,
        "load_ms": round(load_ms, 2),
        "median_infer_ms": round(sorted(latencies)[len(latencies) // 2], 2),
        "max_prob_diff": round(max_prob_diff, 6),
        "mismatches": mismatches,
        "peak_rss_mb": round(rss_mb, 2),
    }


def atomic_write_json(path: Path, data: Any) -> None:
    fd, tmp_name = tempfile.mkstemp(prefix=f".{path.name}.", dir=str(path.parent))
    tmp_path = Path(tmp_name)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            json.dump(data, handle, indent=2)
            handle.write("\n")
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(tmp_path, path)
    except Exception:
        tmp_path.unlink(missing_ok=True)
        raise


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Compare PyTorch BF16 vs ONNX FP16/INT8.")
    parser.add_argument("--snapshot", type=Path, default=DEFAULT_SNAPSHOT)
    parser.add_argument("--onnx-dir", type=Path, default=DEFAULT_ONNX_DIR)
    parser.add_argument("--write-reference", type=Path, default=None)
    args = parser.parse_args(argv)

    refs = load_pytorch_reference(args.snapshot, PARITY_CASES)
    if args.write_reference:
        atomic_write_json(args.write_reference, {"cases": refs})

    results = []
    for name in ("model_fp16.onnx", "model_int8.onnx"):
        candidate = args.onnx_dir / name
        if candidate.is_file():
            results.append(score_onnx_variant(candidate, args.snapshot, refs))
    report = {"variants": results}
    print(json.dumps(report, indent=2))
    if not results or all(r["max_prob_diff"] > 0.01 or r["mismatches"] > 0 for r in results):
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
