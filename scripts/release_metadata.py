#!/usr/bin/env python3
from __future__ import annotations

import argparse
import re
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]

_CHANGELOG_SECTION_RE = re.compile(
    r"^## \[(?P<version>[^\]]+)\](?:\s*-\s*(?P<date>[^\n]+))?\n(?P<body>.*?)(?=^## \[|\Z)",
    re.MULTILINE | re.DOTALL,
)


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Validate release metadata and extract release notes from CHANGELOG.md."
    )
    parser.add_argument(
        "--tag",
        help="Optional git tag to validate. Must match v<workspace-version>.",
    )
    parser.add_argument(
        "--notes-out",
        type=Path,
        help="Write the changelog entry for the current version to this file.",
    )
    parser.add_argument(
        "--print-version",
        action="store_true",
        help="Print the resolved workspace version.",
    )
    parser.add_argument(
        "--print-notes",
        action="store_true",
        help="Print the resolved changelog entry for the current version.",
    )
    args = parser.parse_args()

    version = read_workspace_version(ROOT / "Cargo.toml")
    pyproject_version = read_pyproject_version(ROOT / "pyproject.toml")
    ensure_versions_match(version, pyproject_version)

    if args.tag:
        validate_tag(args.tag, version)

    notes = extract_changelog_entry(ROOT / "CHANGELOG.md", version)

    if args.notes_out is not None:
        args.notes_out.parent.mkdir(parents=True, exist_ok=True)
        args.notes_out.write_text(notes + "\n", encoding="utf-8")

    if args.print_version:
        print(version)

    if args.print_notes:
        print(notes)

    return 0


def read_workspace_version(path: Path) -> str:
    return _read_version(path, "workspace.package")


def read_pyproject_version(path: Path) -> str:
    return _read_version(path, "project")


def ensure_versions_match(workspace_version: str, pyproject_version: str) -> None:
    if workspace_version != pyproject_version:
        raise ValueError(
            f"version mismatch: workspace={workspace_version} pyproject={pyproject_version}"
        )


def validate_tag(tag: str, version: str) -> None:
    expected = f"v{version}"
    if tag != expected:
        raise ValueError(f"tag mismatch: expected {expected}, got {tag}")


def extract_changelog_entry(path: Path, version: str) -> str:
    changelog = path.read_text(encoding="utf-8")
    for match in _CHANGELOG_SECTION_RE.finditer(changelog):
        if match.group("version") != version:
            continue
        header = f"## [{match.group('version')}]"
        if match.group("date"):
            header = f"{header} - {match.group('date')}"
        body = match.group("body").strip()
        if not body:
            raise ValueError(f"CHANGELOG.md entry for {version} is empty")
        return f"{header}\n\n{body}"
    raise ValueError(f"CHANGELOG.md missing version entry for {version}")


def _read_version(path: Path, section: str) -> str:
    text = path.read_text(encoding="utf-8")
    if section == "workspace.package":
        pattern = r"^\[workspace\.package\]$(.*?)^version\s*=\s*\"([^\"]+)\""
    elif section == "project":
        pattern = r"^\[project\]$(.*?)^version\s*=\s*\"([^\"]+)\""
    else:
        raise ValueError(f"unsupported section {section}")
    match = re.search(pattern, text, re.MULTILINE | re.DOTALL)
    if not match:
        raise ValueError(f"failed to read version from {path}")
    return match.group(2)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except ValueError as exc:
        raise SystemExit(str(exc)) from exc
