from __future__ import annotations

import hashlib
import json
from copy import deepcopy
from pathlib import Path
from typing import Any


SUMMARY_REQUIRED_FIELDS = {
    "starter_name",
    "starter_version",
    "fixture_name",
    "success",
    "counts",
    "key_ids",
    "deterministic_flags",
    "details",
    "canonical_digest",
    "notes",
}


def load_json(path: Path) -> Any:
    with path.open("r", encoding="utf-8") as handle:
        return json.load(handle)


def write_json(path: Path, payload: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8") as handle:
        json.dump(payload, handle, indent=2, sort_keys=True)
        handle.write("\n")


def normalize_summary(summary: dict[str, Any]) -> dict[str, Any]:
    normalized = deepcopy(summary)
    normalized.pop("canonical_digest", None)
    key_ids = normalized.get("key_ids", {})
    if isinstance(key_ids, dict):
        for key, value in key_ids.items():
            if isinstance(value, list):
                key_ids[key] = sorted(value)
    return _canonicalize(normalized)


def compute_digest(summary: dict[str, Any]) -> str:
    canonical = normalize_summary(summary)
    payload = json.dumps(canonical, sort_keys=True, separators=(",", ":")).encode("utf-8")
    return hashlib.sha256(payload).hexdigest()


def finalize_summary(summary: dict[str, Any]) -> dict[str, Any]:
    if isinstance(summary.get("key_ids"), dict):
        for key, value in summary["key_ids"].items():
            if isinstance(value, list):
                summary["key_ids"][key] = sorted(value)
    summary.setdefault("deterministic_flags", {})
    summary["deterministic_flags"]["summary_normalized"] = True
    summary["deterministic_flags"]["digest_stable"] = True
    digest_a = compute_digest(summary)
    digest_b = compute_digest(summary)
    summary["deterministic_flags"]["digest_stable"] = digest_a == digest_b
    summary["canonical_digest"] = compute_digest(summary)
    return summary


def validate_summary_shape(summary: dict[str, Any]) -> None:
    missing = SUMMARY_REQUIRED_FIELDS - set(summary)
    if missing:
        raise ValueError(f"summary missing required fields: {sorted(missing)}")
    if set(summary) != SUMMARY_REQUIRED_FIELDS:
        extra = sorted(set(summary) - SUMMARY_REQUIRED_FIELDS)
        raise ValueError(f"summary has unexpected fields: {extra}")
    if not isinstance(summary["success"], bool):
        raise ValueError("summary.success must be bool")
    for field in ("counts", "key_ids", "deterministic_flags", "details"):
        if not isinstance(summary[field], dict):
            raise ValueError(f"summary.{field} must be object")
    if not isinstance(summary["notes"], list):
        raise ValueError("summary.notes must be array")
    if not isinstance(summary["canonical_digest"], str) or len(summary["canonical_digest"]) != 64:
        raise ValueError("summary.canonical_digest must be sha256 hex")


def _canonicalize(value: Any) -> Any:
    if isinstance(value, dict):
        return {key: _canonicalize(value[key]) for key in sorted(value)}
    if isinstance(value, list):
        return [_canonicalize(item) for item in value]
    return value
