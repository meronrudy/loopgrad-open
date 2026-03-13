# Demo Contract Matrix

All demos are fixture-driven and emit a deterministic `DemoSummary` with `canonical_digest`.

## Required demos

- `event_kernel_basic`: schema validation, ingest, query, replay, deterministic digest.
- `event_kernel_ordering_violation`: ordering rejection behavior.
- `replay_cursor_basic`: replay-at boundary and no post-boundary leakage.
- `persistence_roundtrip`: WAL + snapshot restore equivalence.
- `persistence_corrupt_wal`: truncated WAL fails loudly.
- `legacy_temporal_graph_basic`: legacy query semantics and neighbor deduplication.
- `legacy_invalid_time_range`: legacy invalid range rejection.
- `python_pystore_parity`: Python event API parity vs Rust summary contract.
- `python_legacy_parity`: Python legacy API parity vs Rust summary contract.

## Additional focused demos

- `multi_schema_attrs`: multi-schema stats and attribute type mismatch rejection.
- `snapshot_only_restore`: snapshot-only restore equivalence.

## Fixture sources

- `examples/fixtures/event_kernel_basic.json`
- `examples/fixtures/event_kernel_invalid_order.json`
- `examples/fixtures/legacy_temporal_graph.json`

## Verification paths

- Rust: `cargo test --workspace --all-targets`
- Python: `python -m unittest discover -s examples/python -p "test_*.py"`
