"""Append routing decisions as one atomic JSON line each to a private local log."""
from __future__ import annotations

import json
import os
from pathlib import Path
from typing import Any, Mapping

from . import config


def append_decision(record: Mapping[str, Any], path: Path | None = None) -> None:
    target = path if path is not None else config.decision_log_path()
    line = json.dumps(record, sort_keys=True, default=str, separators=(",", ":")) + "\n"
    encoded = line.encode("utf-8")
    target.parent.mkdir(parents=True, exist_ok=True)
    fd = os.open(target, os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600)
    try:
        os.write(fd, encoded)
    finally:
        os.close(fd)


def read_decisions(path: Path | None = None) -> list[dict]:
    target = path if path is not None else config.decision_log_path()
    try:
        lines = target.read_text(encoding="utf-8").splitlines()
    except FileNotFoundError:
        return []
    records: list[dict] = []
    for line in lines:
        if not line.strip():
            continue
        try:
            record = json.loads(line)
        except json.JSONDecodeError:
            continue
        records.append(record)
    return records
