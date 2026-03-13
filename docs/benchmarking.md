# Benchmarking

The benchmark suite is manual-local and separate from correctness/release gates.
Benchmark executables are intentionally excluded from standard `cargo test --all-targets` release gating.

## Scope

The suite covers all OSS surfaces:

- `lg-types` kernel primitives.
- `lg-core` ingest/query/replay paths.
- `lg-io` WAL/snapshot persistence paths.
- `lg-py` Python API surfaces.
- legacy `core` hyperedge store paths.

## Tooling

- `criterion`: wall-clock throughput/latency benchmark targets.
- `iai-callgrind`: instruction-level kernel benchmarking (best effort, Linux + Valgrind).
- Python benchmark module for `PyStore` and `TemporalHypergraph` timing.
- `scripts/benchmark.sh` creates `target/bench-venv` and installs a fresh `lg-py` wheel before Python timing runs.

## Commands

- `bash scripts/benchmark.sh quick`
- `bash scripts/benchmark.sh full`
- `bash scripts/benchmark.sh callgrind`
- `bash scripts/benchmark_smoke.sh`

Equivalent Make targets:

- `make bench-quick`
- `make bench-full`
- `make bench-callgrind`
- `make bench-python`
- `make bench-smoke`

## Modes

- `quick`: runs criterion + python over `small,medium` scenarios.
- `full`: runs criterion + python over `small,medium,large`; runs iai-callgrind if available.
- `callgrind`: runs instruction-level benchmarks only; if Valgrind is unavailable the run is marked skipped and exits successfully.

## Artifact Contract

Each run writes `target/benchmarks/latest/summary.json` with stable key ordering.

Top-level schema:

- `run`: `generated_at_utc`, `rustc`, `profile`, `mode`
- `scenario_ids`: sorted scenario identifiers
- `metrics`: list of metric records
- `notes`: non-fatal warnings/skips

Metric record schema:

- `tool`: `criterion` | `python` | `iai-callgrind`
- `benchmark`: benchmark identifier
- `scenario`: `small` | `medium` | `large` | `kernel`
- `metric`: e.g., `ns_per_iter`, `ops_per_sec`, `instructions`
- `unit`: e.g., `ns/op`, `ops/s`, `instructions`
- `value`: numeric value

## Determinism

Rust and Python benchmark fixtures are deterministic and use fixed scenario families (`small`, `medium`, `large`) with seeded generation. Benchmark inputs never derive from wall-clock time.
