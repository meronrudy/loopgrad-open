#!/usr/bin/env python3
from __future__ import annotations

import argparse
import email
import glob
import hashlib
import tarfile
import zipfile
from pathlib import Path

from scripts.release_metadata import (
    ensure_versions_match,
    extract_changelog_entry,
    read_pyproject_version,
    read_workspace_version,
)

ROOT = Path(__file__).resolve().parents[1]


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Audit built release artifacts and their checksum manifest."
    )
    parser.add_argument(
        "--wheel-glob",
        default="target/wheels/*.whl",
        help="Wheel artifact glob, relative to the repository root.",
    )
    parser.add_argument(
        "--sdist-glob",
        default="target/dist/*.tar.gz",
        help="Source distribution glob, relative to the repository root.",
    )
    parser.add_argument(
        "--checksum-file",
        default="target/release/SHA256SUMS.txt",
        help="Checksum manifest path, relative to the repository root.",
    )
    args = parser.parse_args()

    version = read_workspace_version(ROOT / "Cargo.toml")
    pyproject_version = read_pyproject_version(ROOT / "pyproject.toml")
    ensure_versions_match(version, pyproject_version)
    extract_changelog_entry(ROOT / "CHANGELOG.md", version)

    wheels = collect_paths(args.wheel_glob)
    sdists = collect_paths(args.sdist_glob)
    checksums = ROOT / args.checksum_file

    for wheel in wheels:
        audit_wheel(wheel, version)
    for sdist in sdists:
        audit_sdist(sdist)
    audit_checksums(checksums, [*wheels, *sdists])
    print("release artifact audit passed")
    return 0


def collect_paths(pattern: str) -> list[Path]:
    matches = sorted(Path(path) for path in glob.glob(str(ROOT / pattern)))
    if not matches:
        raise SystemExit(f"missing artifact for pattern {pattern}")
    return matches


def audit_wheel(path: Path, version: str) -> None:
    dist_prefix = f"loopgrad-{version}.dist-info/"
    required_files = {
        "loopgrad/__init__.py",
        f"{dist_prefix}METADATA",
        f"{dist_prefix}licenses/LICENSE-APACHE",
        f"{dist_prefix}licenses/LICENSE-MIT",
    }
    with zipfile.ZipFile(path) as archive:
        names = set(archive.namelist())
        missing = sorted(required_files - names)
        if missing:
            raise SystemExit(f"wheel missing files: {missing}")

        metadata_name = f"{dist_prefix}METADATA"
        metadata = email.message_from_bytes(archive.read(metadata_name))

    if metadata.get("Name") != "loopgrad":
        raise SystemExit(f"wheel metadata has unexpected Name={metadata.get('Name')}")
    if metadata.get("Version") != version:
        raise SystemExit(f"wheel metadata has unexpected Version={metadata.get('Version')}")
    if not metadata.get("Home-Page"):
        raise SystemExit("wheel metadata missing Home-Page")

    required_urls = {"Homepage", "Repository", "Documentation", "Issues"}
    present_urls = {
        entry.split(",", 1)[0].strip() for entry in metadata.get_all("Project-URL", [])
    }
    missing_urls = sorted(required_urls - present_urls)
    if missing_urls:
        raise SystemExit(f"wheel metadata missing Project-URL labels: {missing_urls}")


def audit_sdist(path: Path) -> None:
    required_suffixes = {
        "LICENSE-APACHE",
        "LICENSE-MIT",
        "CHANGELOG.md",
        "RELEASE.md",
        "docs/index.md",
        "starters/index.md",
        "scripts/release_check.sh",
    }
    with tarfile.open(path, "r:gz") as archive:
        names = archive.getnames()
    missing = sorted(
        suffix for suffix in required_suffixes if not any(name.endswith(suffix) for name in names)
    )
    if missing:
        raise SystemExit(f"sdist missing files: {missing}")


def audit_checksums(path: Path, artifacts: list[Path]) -> None:
    if not path.exists():
        raise SystemExit(f"missing checksum manifest: {path}")

    lines = [line.strip() for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]
    expected_names = sorted(artifact.name for artifact in artifacts)
    actual_names: list[str] = []

    for line in lines:
        parts = line.split()
        if len(parts) != 2:
            raise SystemExit(f"invalid checksum manifest line: {line}")
        digest, name = parts
        if len(digest) != 64 or any(ch not in "0123456789abcdef" for ch in digest):
            raise SystemExit(f"invalid sha256 digest for {name}")
        actual_names.append(name)

    if sorted(actual_names) != expected_names:
        raise SystemExit(
            f"checksum manifest mismatch: expected {expected_names}, got {sorted(actual_names)}"
        )

    by_name = {artifact.name: artifact for artifact in artifacts}
    for line in lines:
        digest, name = line.split()
        actual = sha256(by_name[name])
        if digest != actual:
            raise SystemExit(f"checksum mismatch for {name}")


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


if __name__ == "__main__":
    raise SystemExit(main())
