from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[3]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from starters.common.helpers.normalize_summary import write_json
from starters.common.helpers.starter_runtime import run_family

STARTER_FAMILY = "robotics-near-collision"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--fixture", required=True)
    parser.add_argument("--output", required=True)
    args = parser.parse_args()

    # Every starter consumes one fixture and writes one summary artifact.
    fixture_path = Path(args.fixture)
    output_path = Path(args.output)

    # Family-specific logic lives in the shared runtime so the Python and Rust
    # starter variants stay aligned on one contract.
    summary = run_family(STARTER_FAMILY, fixture_path)

    # Write the machine-readable artifact first, then print the same payload
    # for developers running the starter manually.
    write_json(output_path, summary)
    print(json.dumps(summary, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
