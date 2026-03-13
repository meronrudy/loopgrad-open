from __future__ import annotations

import hashlib
import tempfile
import unittest
from pathlib import Path

from scripts.release_artifact_manifest import collect_artifacts, render_manifest, sha256


class ReleaseArtifactManifestTests(unittest.TestCase):
    def test_render_manifest_is_sorted_by_filename(self) -> None:
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            alpha = root / "alpha.whl"
            zeta = root / "zeta.tar.gz"
            alpha.write_bytes(b"alpha")
            zeta.write_bytes(b"zeta")

            manifest = render_manifest([zeta, alpha])
            lines = manifest.strip().splitlines()

        self.assertEqual(lines[0].split()[1], "alpha.whl")
        self.assertEqual(lines[1].split()[1], "zeta.tar.gz")

    def test_sha256_matches_hashlib(self) -> None:
        with tempfile.TemporaryDirectory() as temp_dir:
            path = Path(temp_dir) / "artifact.bin"
            payload = b"loopgrad-release"
            path.write_bytes(payload)

            expected = hashlib.sha256(payload).hexdigest()
            self.assertEqual(sha256(path), expected)

    def test_collect_artifacts_rejects_duplicate_names(self) -> None:
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as temp_dir:
            root = Path(temp_dir)
            first_dir = root / "first"
            second_dir = root / "second"
            first_dir.mkdir()
            second_dir.mkdir()
            (first_dir / "dup.whl").write_bytes(b"a")
            (second_dir / "dup.whl").write_bytes(b"b")

            with self.assertRaisesRegex(ValueError, "duplicate artifact name"):
                collect_artifacts(
                    [
                        f"{first_dir.relative_to(Path.cwd())}/*.whl",
                        f"{second_dir.relative_to(Path.cwd())}/*.whl",
                    ]
                )


if __name__ == "__main__":
    unittest.main()
