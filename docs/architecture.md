# Architecture (Implementation-Only)

Loopgrad Foundation is a deterministic temporal event kernel with a Rust core and Python bindings. The OSS surface area is limited to kernel storage, persistence primitives, and bindings.

## Kernel boundaries

- `lg-types`: shared primitives, schema registry, and event DTOs.
- `lg-core`: in-memory event store, deterministic ingest, replay cursor, query engine.
- `lg-io`: WAL and snapshot persistence for `lg-core`.
- `lg-py`: Python bindings exposing the event kernel and the legacy hyperedge API.
- `core`: legacy hyperedge engine kept for backward compatibility.
- `lg-bench`: deterministic fixtures plus Criterion/iai-callgrind benchmark harnesses.

## Determinism model

- Event ingest order is validated to prevent time regressions. Ingest rejects events whose `(ts_ns, source_id, source_seq_no)` sort before the previous event.
- All persisted state is derived from canonical event input order.
- Replay cursor iterates events in ingest order and supports time-based seeking using stored timestamps.

## Store layout

The event store uses a structure-of-arrays layout:

- Event scalars are stored in parallel vectors: `event_ids`, `timestamps_ns`, `event_types`, `source_ids`, `source_seq_nos`, `ingest_seq_nos`.
- Membership is stored in a contiguous `memberships` arena with per-event `edge_ranges` pointing into the arena.
- Attribute maps are stored per event in `attrs`.

## Indexing and query

- Per-vertex and per-type Roaring bitmaps track event ordinals.
- Query combines bitmap intersections for `contains` and `event_type`, then filters by time range.
- Query results are returned as `EventView` records sorted by `(ts_ns, event_id)`.

## Persistence and replay

- WAL is an append-only file of length-prefixed bincode-serialized `EventRecord` values.
- Snapshot is a JSON array of `EventRecord` values.
- Restore replays the snapshot event inputs into a fresh store using the same schema registry.

## Bindings

- Python exposes `PyStore` for the event kernel and `TemporalHypergraph` for the legacy hyperedge store.
- The Rust kernel remains Python-agnostic; the binding crate handles conversions and error mapping.
