#!/usr/bin/env python3
from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from starters.common.helpers.normalize_summary import (  # noqa: E402
    compute_digest,
    load_json,
    validate_summary_shape,
)


MANIFEST_PATH = ROOT / "starters" / "manifest.json"
MANIFEST_SCHEMA_PATH = ROOT / "starters" / "common" / "schemas" / "manifest.schema.json"
SUMMARY_SCHEMA_PATH = ROOT / "starters" / "common" / "schemas" / "summary.schema.json"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args()

    manifest = validate_manifest()
    if args.smoke:
        run_smoke(manifest)
    else:
        print("starter manifest validation passed")
    return 0


def validate_manifest() -> dict[str, Any]:
    manifest = load_json(MANIFEST_PATH)
    manifest_schema = load_json(MANIFEST_SCHEMA_PATH)
    summary_schema = load_json(SUMMARY_SCHEMA_PATH)

    for schema_name, schema in (
        ("manifest", manifest_schema),
        ("summary", summary_schema),
    ):
        if schema.get("type") != "object":
            raise ValueError(f"{schema_name} schema must be an object schema")
        if "required" not in schema:
            raise ValueError(f"{schema_name} schema missing required field list")

    if manifest.get("starter_version") != "v1":
        raise ValueError("manifest starter_version must be v1")

    families = manifest.get("families")
    if not isinstance(families, list) or not families:
        raise ValueError("manifest.families must be a non-empty array")

    seen_families: set[str] = set()
    for family in families:
        family_id = family.get("family")
        if not isinstance(family_id, str) or not family_id:
            raise ValueError("family id must be non-empty string")
        if family_id in seen_families:
            raise ValueError(f"duplicate family id {family_id}")
        seen_families.add(family_id)

        if not isinstance(family.get("invariant"), str) or not family["invariant"].strip():
            raise ValueError(f"{family_id}: invariant must be non-empty string")

        fixture_path = ROOT / family["fixture"]
        expected_path = ROOT / family["expected_summary"]
        if not fixture_path.exists():
            raise ValueError(f"{family_id}: missing fixture {fixture_path}")
        if not expected_path.exists():
            raise ValueError(f"{family_id}: missing expected summary {expected_path}")

        fixture = validate_fixture(family_id, fixture_path)
        expected = load_json(expected_path)
        validate_summary_shape(expected)
        expected_digest = compute_digest(expected)
        if expected_digest != expected["canonical_digest"]:
            raise ValueError(
                f"{family_id}: expected summary digest mismatch "
                f"{expected_digest} != {expected['canonical_digest']}"
            )
        if expected["fixture_name"] != fixture["fixture_name"]:
            raise ValueError(f"{family_id}: expected summary fixture_name mismatch")

        variants = family.get("variants")
        if not isinstance(variants, list) or len(variants) != 2:
            raise ValueError(f"{family_id}: variants must contain rust and python entries")
        languages = {variant.get("language") for variant in variants}
        if languages != {"rust", "python"}:
            raise ValueError(f"{family_id}: variants must include rust and python")

        for variant in variants:
            validate_variant(family_id, variant)

    return manifest


def validate_fixture(family_id: str, fixture_path: Path) -> dict[str, Any]:
    fixture = load_json(fixture_path)
    required = {"fixture_name", "fixture_version", "schemas", "events", "config"}
    missing = required - set(fixture)
    if missing:
        raise ValueError(f"{family_id}: fixture missing fields {sorted(missing)}")
    if fixture["fixture_version"] != "v1":
        raise ValueError(f"{family_id}: fixture_version must be v1")
    if not isinstance(fixture["schemas"], list) or not fixture["schemas"]:
        raise ValueError(f"{family_id}: fixture.schemas must be non-empty array")
    if not isinstance(fixture["events"], list) or not fixture["events"]:
        raise ValueError(f"{family_id}: fixture.events must be non-empty array")
    return fixture


def validate_variant(family_id: str, variant: dict[str, Any]) -> None:
    entry_path = ROOT / variant["entry"]
    output_path = variant["output"]
    if not entry_path.exists():
        raise ValueError(f"{family_id}: missing entry {entry_path}")
    if not output_path.startswith(f"target/starters/{family_id}/"):
        raise ValueError(f"{family_id}: output must live under target/starters")
    command = variant.get("smoke_command")
    if not isinstance(command, list) or not command:
        raise ValueError(f"{family_id}: smoke_command must be non-empty array")


def run_smoke(manifest: dict[str, Any]) -> None:
    for family in manifest["families"]:
        family_id = family["family"]
        expected = load_json(ROOT / family["expected_summary"])
        results: dict[str, dict[str, Any]] = {}

        for variant in family["variants"]:
            proc = subprocess.run(
                variant["smoke_command"],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
            if proc.returncode != 0:
                raise AssertionError(
                    f"{family_id}/{variant['language']}: smoke command failed\n"
                    f"stdout:\n{proc.stdout}\n"
                    f"stderr:\n{proc.stderr}"
                )
            actual = load_json(ROOT / variant["output"])
            validate_summary_shape(actual)
            actual_digest = compute_digest(actual)
            if actual_digest != actual["canonical_digest"]:
                raise AssertionError(
                    f"{family_id}/{variant['language']}: digest mismatch "
                    f"{actual_digest} != {actual['canonical_digest']}"
                )
            if actual != expected:
                raise AssertionError(
                    f"{family_id}/{variant['language']}: expected summary mismatch\n"
                    f"{render_diff(expected, actual)}"
                )
            results[variant["language"]] = actual

        if results["rust"] != results["python"]:
            raise AssertionError(
                f"{family_id}: rust/python parity mismatch\n"
                f"{render_diff(results['rust'], results['python'])}"
            )

    print("starter smoke passed")


def render_diff(expected: Any, actual: Any) -> str:
    diff = first_diff("$", expected, actual)
    return diff or (
        "objects differ but no first diff found\n"
        f"expected={json.dumps(expected, indent=2, sort_keys=True)}\n"
        f"actual={json.dumps(actual, indent=2, sort_keys=True)}"
    )


def first_diff(path: str, expected: Any, actual: Any) -> str | None:
    if isinstance(expected, dict) and isinstance(actual, dict):
        for key in sorted(expected):
            if key not in actual:
                return f"{path}.{key}: missing in actual"
            diff = first_diff(f"{path}.{key}", expected[key], actual[key])
            if diff:
                return diff
        for key in sorted(actual):
            if key not in expected:
                return f"{path}.{key}: unexpected in actual"
        return None
    if isinstance(expected, list) and isinstance(actual, list):
        if len(expected) != len(actual):
            return f"{path}: array length differs ({len(expected)} != {len(actual)})"
        for idx, (left, right) in enumerate(zip(expected, actual)):
            diff = first_diff(f"{path}[{idx}]", left, right)
            if diff:
                return diff
        return None
    if expected != actual:
        return f"{path}: expected {expected!r}, got {actual!r}"
    return None


if __name__ == "__main__":
    raise SystemExit(main())
