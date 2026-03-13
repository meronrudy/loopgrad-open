from __future__ import annotations

import subprocess
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


class ValidateStartersTests(unittest.TestCase):
    def test_validation_script_passes(self) -> None:
        subprocess.run(
            ["python3", "scripts/validate_starters.py"],
            cwd=ROOT,
            check=True,
        )


if __name__ == "__main__":
    unittest.main()
