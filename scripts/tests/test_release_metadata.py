from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from scripts.release_metadata import (
    ROOT,
    ensure_versions_match,
    extract_changelog_entry,
    read_pyproject_version,
    read_workspace_version,
    validate_tag,
)


class ReleaseMetadataTests(unittest.TestCase):
    def test_repo_versions_match(self) -> None:
        workspace_version = read_workspace_version(ROOT / "Cargo.toml")
        pyproject_version = read_pyproject_version(ROOT / "pyproject.toml")
        ensure_versions_match(workspace_version, pyproject_version)

    def test_extracts_current_release_notes(self) -> None:
        version = read_workspace_version(ROOT / "Cargo.toml")
        notes = extract_changelog_entry(ROOT / "CHANGELOG.md", version)
        self.assertIn(f"## [{version}]", notes)
        self.assertIn("### Added", notes)

    def test_validate_tag_rejects_mismatch(self) -> None:
        version = read_workspace_version(ROOT / "Cargo.toml")
        validate_tag(f"v{version}", version)
        with self.assertRaisesRegex(ValueError, "tag mismatch"):
            validate_tag("v999.0.0", version)

    def test_release_notes_can_be_written_cleanly(self) -> None:
        version = read_workspace_version(ROOT / "Cargo.toml")
        notes = extract_changelog_entry(ROOT / "CHANGELOG.md", version)
        with tempfile.TemporaryDirectory() as temp_dir:
            output = Path(temp_dir) / "release-notes.md"
            output.write_text(notes + "\n", encoding="utf-8")
            written = output.read_text(encoding="utf-8")
        self.assertTrue(written.endswith("\n"))
        self.assertIn(version, written)


if __name__ == "__main__":
    unittest.main()
