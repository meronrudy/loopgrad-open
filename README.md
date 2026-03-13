# loopgrad Foundation OSS

Open-source deterministic temporal event kernel implemented in Rust with Python bindings.

## Why this exists

Temporal systems need to explain **what happened**, **when**, and **with which participants**. The Foundation kernel treats events as first-class units and guarantees deterministic replay, so state can be reconstructed exactly from canonical ingest order.

## What you get (OSS)

- Deterministic event store with replay cursor and time-bounded queries.
- Schema-validated event ingest with canonical hashing.
- WAL + snapshot persistence primitives.
- Rust API and Python bindings.
- Legacy hyperedge API maintained for backward compatibility.

## Core concepts (implementation-only)

- **Event**: timestamped hyperedge with vertices and typed attributes.
- **Determinism**: ingest is ordered and validated by `(ts_ns, source_id, source_seq_no)`.
- **Replay**: cursor iterates events in canonical order for reproducible state.
- **SoA layout**: hot data stored in parallel vectors for efficient scans.

## Repository layout

- `crates/lg-types`: core primitives, schema definitions, event DTOs.
- `crates/lg-core`: deterministic event store, replay cursor, query engine.
- `crates/lg-io`: WAL + snapshot persistence helpers.
- `crates/lg-py`: Python extension exposing event + legacy APIs.
- `crates/core`: legacy hyperedge store (separate engine).
- `crates/lg-bench`: deterministic benchmark fixtures and benchmark harnesses.

## Documentation

Start with `docs/index.md` for the full OSS reference set.

## Deterministic demo coverage

The repository includes fixture-driven demos that are executable and test-enforced.

- Rust demos: `cargo test --workspace --all-targets`
- Python parity demos: `python -m unittest discover -s examples/python -p \"test_*.py\"`
- Shared fixtures: `examples/fixtures/`
- Demo contract matrix: `docs/demo-matrix.md`

## Benchmarking

- Local benchmark runner: `bash scripts/benchmark.sh [quick|full|callgrind]`
- Make targets: `make bench-quick`, `make bench-full`, `make bench-callgrind`, `make bench-python`
- Benchmark reference: `docs/benchmarking.md`
- Output artifact: `target/benchmarks/latest/summary.json`

## Starter apps

- Portfolio landing page: `starters/index.md`
- Contract: `starters/starter-spec.md`
- Validation + parity smoke: `make starters-smoke`
- Shared fixtures and expected summaries: `starters/common/fixtures/`, `starters/common/expected/`

## Release readiness

- Local release gate: `bash scripts/release_check.sh`
- Release checklist: `RELEASE.md`
- Release docs: `docs/release-readiness.md`
- Implementation backlog: `docs/implementation-todo.md`

## Status

This repository documents and implements the OSS kernel only. The docs are implementation-only and describe current behavior.

## License

Dual-licensed under MIT or Apache-2.0, at your option.
