#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

bash scripts/benchmark.sh quick > /tmp/loopgrad_bench_quick.out

python3 - <<'PY'
import json
from pathlib import Path

path = Path("target/benchmarks/latest/summary.json")
if not path.exists():
    raise SystemExit("missing benchmark summary after quick run")

payload = json.loads(path.read_text(encoding="utf-8"))
required = {"run", "scenario_ids", "metrics", "notes"}
missing = required - payload.keys()
if missing:
    raise SystemExit(f"benchmark summary missing keys: {sorted(missing)}")
PY

CALLGRIND_OUTPUT="$(bash scripts/benchmark.sh callgrind)"
if [[ "$(uname -s)" != "Linux" || -z "$(command -v valgrind || true)" ]]; then
  if ! grep -qi "skipped: valgrind unavailable" <<<"$CALLGRIND_OUTPUT"; then
    echo "expected clear valgrind unavailable skip message" >&2
    exit 1
  fi
fi

echo "benchmark smoke checks passed"
