#!/usr/bin/env python3
from __future__ import annotations

import argparse
import glob
import hashlib
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Generate a deterministic SHA-256 manifest for release artifacts."
    )
    parser.add_argument(
        "--glob",
        dest="patterns",
        action="append",
        required=True,
        help="Artifact glob pattern, relative to the repository root.",
    )
    parser.add_argument(
        "--output",
        type=Path,
        required=True,
        help="Output file for the checksum manifest.",
    )
    args = parser.parse_args()

    artifacts = collect_artifacts(args.patterns)
    manifest = render_manifest(artifacts)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(manifest, encoding="utf-8")
    return 0


def collect_artifacts(patterns: list[str]) -> list[Path]:
    artifacts: list[Path] = []
    seen_names: set[str] = set()
    for pattern in patterns:
        matches = sorted(Path(path) for path in glob.glob(str(ROOT / pattern)))
        if not matches:
            raise ValueError(f"missing artifact for pattern {pattern}")
        for match in matches:
            name = match.name
            if name in seen_names:
                raise ValueError(f"duplicate artifact name in manifest inputs: {name}")
            artifacts.append(match)
            seen_names.add(name)
    return sorted(artifacts, key=lambda path: path.name)


def render_manifest(artifacts: list[Path]) -> str:
    ordered = sorted(artifacts, key=lambda path: path.name)
    return "\n".join(f"{sha256(path)}  {path.name}" for path in ordered) + "\n"


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except ValueError as exc:
        raise SystemExit(str(exc)) from exc
