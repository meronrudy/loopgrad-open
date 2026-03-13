#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

# Keep temporary files on workspace storage by default.
if [[ "${LOOPGRAD_USE_SYSTEM_TMPDIR:-0}" != "1" ]]; then
  export TMPDIR="$ROOT_DIR/target/tmp"
fi
mkdir -p "$TMPDIR"

MODE="${1:-quick}"
case "$MODE" in
  quick|full|callgrind) ;;
  *)
    echo "usage: scripts/benchmark.sh [quick|full|callgrind]" >&2
    exit 1
    ;;
esac

OUT_DIR="$ROOT_DIR/target/benchmarks/latest"
WORK_DIR="$ROOT_DIR/target/benchmarks/work"
mkdir -p "$OUT_DIR" "$WORK_DIR"
rm -f "$WORK_DIR"/*.json "$WORK_DIR"/*.out

if [[ "$MODE" == "quick" ]]; then
  export LG_BENCH_SCENARIOS="small,medium"
else
  export LG_BENCH_SCENARIOS="small,medium,large"
fi

NOTES_FILE="$WORK_DIR/notes.txt"
: > "$NOTES_FILE"

run_criterion() {
  local bench_name="$1"
  local output_file="$WORK_DIR/${bench_name}.out"
  cargo bench -p lg-bench --bench "$bench_name" -- --output-format bencher > "$output_file"
}

if [[ "$MODE" != "callgrind" ]]; then
  echo "running criterion benchmarks (scenarios: $LG_BENCH_SCENARIOS)"
  run_criterion criterion_types
  run_criterion criterion_core
  run_criterion criterion_io
  run_criterion criterion_legacy

  python3 - "$WORK_DIR" <<'PY'
import json
import pathlib
import re
import sys

work_dir = pathlib.Path(sys.argv[1])
pattern = re.compile(r"^test\s+(.+?)\s+\.\.\.\s+bench:\s+([0-9,]+)\s+ns/iter", re.MULTILINE)

metrics = []
for file_path in sorted(work_dir.glob("criterion_*.out")):
    text = file_path.read_text(encoding="utf-8")
    for name, ns_raw in pattern.findall(text):
        ns = float(ns_raw.replace(",", ""))
        ops = 0.0 if ns <= 0 else 1_000_000_000.0 / ns
        parts = name.split("/")
        scenario = parts[-1] if parts[-1] in {"small", "medium", "large"} else "unknown"
        benchmark = "/".join(parts[:-1]) if scenario != "unknown" else name

        metrics.append(
            {
                "tool": "criterion",
                "benchmark": benchmark,
                "scenario": scenario,
                "metric": "ns_per_iter",
                "unit": "ns/op",
                "value": round(ns, 3),
            }
        )
        metrics.append(
            {
                "tool": "criterion",
                "benchmark": benchmark,
                "scenario": scenario,
                "metric": "ops_per_sec",
                "unit": "ops/s",
                "value": round(ops, 3),
            }
        )

metrics.sort(key=lambda m: (m["tool"], m["benchmark"], m["scenario"], m["metric"]))
(work_dir / "criterion_metrics.json").write_text(json.dumps(metrics, sort_keys=True, indent=2) + "\n", encoding="utf-8")
PY

  echo "building lg-py wheel for python benchmarks"
  VENV_DIR="$ROOT_DIR/target/bench-venv"
  python3 -m venv "$VENV_DIR"
  # shellcheck disable=SC1090
  source "$VENV_DIR/bin/activate"
  python -m pip install --upgrade pip maturin
  rm -f target/wheels/loopgrad-*.whl
  python -m maturin build --manifest-path crates/lg-py/Cargo.toml --release --locked --interpreter python
  python -m pip install --force-reinstall target/wheels/loopgrad-*.whl

  echo "running python benchmarks"
  python -m examples.python.benchmarks.bench_python --mode "$MODE" --output "$WORK_DIR/python_summary.json" > "$WORK_DIR/python.out"
  deactivate
fi

if [[ "$MODE" == "full" || "$MODE" == "callgrind" ]]; then
  if [[ "$(uname -s)" != "Linux" || -z "$(command -v valgrind || true)" ]]; then
    echo "skipped: valgrind unavailable (callgrind benchmarks require Linux + valgrind)" | tee -a "$NOTES_FILE"
  else
    echo "running iai-callgrind benchmarks"
    cargo bench -p lg-bench --features callgrind --bench iai_kernels > "$WORK_DIR/iai_kernels.out"

    python3 - "$WORK_DIR" <<'PY'
import json
import pathlib
import re
import sys

work_dir = pathlib.Path(sys.argv[1])
out_file = work_dir / "iai_kernels.out"
metrics = []
if out_file.exists():
    text = out_file.read_text(encoding="utf-8")
    pattern = re.compile(r"([A-Za-z0-9_:/.\-]+).*?[Ii]nstructions:\s*([0-9,]+)")
    for bench_name, raw in pattern.findall(text):
        metrics.append(
            {
                "tool": "iai-callgrind",
                "benchmark": bench_name,
                "scenario": "kernel",
                "metric": "instructions",
                "unit": "instructions",
                "value": float(raw.replace(",", "")),
            }
        )

metrics.sort(key=lambda m: (m["tool"], m["benchmark"], m["scenario"], m["metric"]))
(work_dir / "iai_metrics.json").write_text(json.dumps(metrics, sort_keys=True, indent=2) + "\n", encoding="utf-8")
PY

    if [[ -f "$WORK_DIR/iai_metrics.json" && "$(cat "$WORK_DIR/iai_metrics.json")" == "[]" ]]; then
      echo "warning: iai-callgrind output captured but instruction metrics were not parsed" | tee -a "$NOTES_FILE"
    fi
  fi
fi

python3 - "$MODE" "$WORK_DIR" "$OUT_DIR" <<'PY'
import datetime as dt
import json
import pathlib
import subprocess
import sys

mode = sys.argv[1]
work_dir = pathlib.Path(sys.argv[2])
out_dir = pathlib.Path(sys.argv[3])

metrics = []
for name in ("criterion_metrics.json", "python_summary.json", "iai_metrics.json"):
    path = work_dir / name
    if not path.exists():
        continue
    data = json.loads(path.read_text(encoding="utf-8"))
    if isinstance(data, dict):
        metrics.extend(data.get("metrics", []))
    elif isinstance(data, list):
        metrics.extend(data)

metrics.sort(key=lambda m: (m.get("tool", ""), m.get("benchmark", ""), m.get("scenario", ""), m.get("metric", ""), str(m.get("value", ""))))

scenario_ids = sorted({m.get("scenario", "unknown") for m in metrics if m.get("scenario")})
notes_path = work_dir / "notes.txt"
notes = []
if notes_path.exists():
    notes = [line.strip() for line in notes_path.read_text(encoding="utf-8").splitlines() if line.strip()]

rustc = subprocess.run(["rustc", "--version"], check=True, capture_output=True, text=True).stdout.strip()
summary = {
    "run": {
        "generated_at_utc": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "rustc": rustc,
        "profile": "bench",
        "mode": mode,
    },
    "scenario_ids": scenario_ids,
    "metrics": metrics,
    "notes": notes,
}

out_path = out_dir / "summary.json"
out_path.write_text(json.dumps(summary, sort_keys=True, indent=2) + "\n", encoding="utf-8")
print(json.dumps(summary, sort_keys=True, indent=2))
PY

echo "benchmark summary written to target/benchmarks/latest/summary.json"

if [[ "$MODE" == "callgrind" && -s "$NOTES_FILE" ]]; then
  if grep -qi "skipped: valgrind unavailable" "$NOTES_FILE"; then
    # Explicitly succeed with a clear message in unsupported environments.
    exit 0
  fi
fi
