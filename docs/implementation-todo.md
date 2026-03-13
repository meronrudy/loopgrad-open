# Implementation TODO (OSS)

Audit date: March 8, 2026.

This backlog tracks remaining implementation and hardening work in the current open-source codebase.

## Completed in this pass

- Added `repository`, `homepage`, and `documentation` metadata inheritance in workspace and crate manifests.
- Hardened WAL decoding to fail on truncated length headers and truncated payloads (`crates/lg-io/src/wal.rs`).
- Added WAL corruption unit tests for truncated header/body cases (`crates/lg-io/src/tests.rs`).
- Hardened Python ingest validation so malformed `source_id`, `source_seq_no`, `ts_ns`, `event_type`, and `vertices` fail explicitly instead of silently defaulting (`crates/lg-py/src/lib.rs`).
- Removed an invariant `expect` in legacy edge insertion path by computing adjacency endpoints before moving edge data (`crates/core/src/store.rs`).

## P0: Release-Critical Hardening

- Replace panic-based hashing in `EventRecord::canonical_bytes()` with a fallible API (`Result`) and propagate typed errors to call sites (`crates/lg-types/src/event.rs`).
- Persist and restore schema registry state in snapshots/WAL replay; current `restore_store()` re-registers demo schemas and is not schema-agnostic (`crates/lg-io/src/snapshot.rs`).
- Add integrity checks to WAL records (record checksum and format version) to detect corruption/mismatch earlier (`crates/lg-io/src/wal.rs`).
- Add explicit `sync`/`fsync` policy controls for WAL durability tiers instead of only `flush` (`crates/lg-io/src/wal.rs`).
- Convert `lg-io` public API from `anyhow::Result` to typed error enums for stable failure contracts (`crates/lg-io/src/lib.rs`, `crates/lg-io/src/wal.rs`, `crates/lg-io/src/snapshot.rs`).

## P1: API and Determinism Hardening

- Define and document duplicate-event policy (allow/reject identical `(ts_ns, source_id, source_seq_no)` tuples) and enforce it in ingest path (`crates/lg-core/src/store.rs`).
- Add query-level `limit` and deterministic secondary ordering options to reduce full-result allocations in large scans (`crates/lg-core/src/query.rs`, `crates/lg-core/src/store.rs`).
- Add dedicated integration tests for replay boundary semantics across same-timestamp events and mixed source IDs (`crates/lg-core/src/tests.rs` and demo fixtures).
- Remove or explicitly deprecate duplicate legacy binding crate `crates/python` to avoid drift with `crates/lg-py`.
- Add compatibility tests for JSON snapshot schema evolution/versioning (`crates/lg-io/src/tests.rs`).

## P2: Performance and Surface Completion

- Introduce optional interned event-type IDs in `lg-core` hot paths to reduce repeated `String` cloning (`crates/lg-core/src/store.rs`).
- Add optional time-slice indexes for faster bounded range scans on large event sets (`crates/lg-core/src/store.rs`).
- Add Arrow-based zero-copy export path in Python bindings; current API returns JSON strings (`crates/lg-py/src/lib.rs`).
- Add batched ingest APIs for Rust and Python with explicit partial-failure behavior.

## Stub and Placeholder Audit

- No `todo!()` or `unimplemented!()` markers were found in runtime crates.
- Remaining panic sites:
  - Runtime: `crates/lg-types/src/event.rs` (`canonical_bytes()` serialization `expect`).
  - Demo harness only: `crates/lg-demo/src/lib.rs` uses panic-based fixture/assert helpers by design.

## Recommended next sequence

1. Complete P0 items for error-contract and persistence correctness.
2. Lock public error semantics and snapshot/WAL compatibility tests.
3. Then optimize hot-path data/layout and Python transport.
