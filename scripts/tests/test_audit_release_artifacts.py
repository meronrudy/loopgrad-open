from __future__ import annotations

import hashlib
import tempfile
import unittest
from pathlib import Path

from scripts.audit_release_artifacts import audit_checksums, collect_paths


class AuditReleaseArtifactsTests(unittest.TestCase):
    def test_collect_paths_returns_sorted_matches(self) -> None:
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as temp_dir:
            root = Path(temp_dir)
            (root / "b.whl").write_bytes(b"b")
            (root / "a.whl").write_bytes(b"a")

            matches = collect_paths(f"{root.relative_to(Path.cwd())}/*.whl")

        self.assertEqual([path.name for path in matches], ["a.whl", "b.whl"])

    def test_audit_checksums_accepts_multiple_artifacts(self) -> None:
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as temp_dir:
            root = Path(temp_dir)
            wheel = root / "loopgrad-a.whl"
            sdist = root / "loopgrad.tar.gz"
            wheel.write_bytes(b"wheel-bytes")
            sdist.write_bytes(b"sdist-bytes")
            checksum_file = root / "SHA256SUMS.txt"
            checksum_file.write_text(
                "\n".join(
                    [
                        f"{hashlib.sha256(wheel.read_bytes()).hexdigest()}  {wheel.name}",
                        f"{hashlib.sha256(sdist.read_bytes()).hexdigest()}  {sdist.name}",
                    ]
                )
                + "\n",
                encoding="utf-8",
            )

            audit_checksums(checksum_file, [wheel, sdist])


if __name__ == "__main__":
    unittest.main()
