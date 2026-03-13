# Storage and Replay

## In-memory layout

The core store is a structure-of-arrays design optimized for sequential scans and bitmap intersections.

- `event_ids: Vec<EventId>`
- `timestamps_ns: Vec<TimestampNs>`
- `event_types: Vec<String>`
- `edge_ranges: Vec<(u32, u32)>`
- `memberships: Vec<VertexId>`
- `attrs: Vec<IndexMap<String, AttrValue>>`
- `source_ids: Vec<SourceId>`
- `source_seq_nos: Vec<u64>`
- `ingest_seq_nos: Vec<IngestSeqNo>`

`edge_ranges` references slices within `memberships` for each event.

## Indexes

- `vertex_to_events: HashMap<VertexId, RoaringBitmap>`
- `type_to_events: HashMap<String, RoaringBitmap>`

These track event ordinals (index into the SoA vectors).

## Ordering guarantees

- Ingest order is validated to be non-decreasing by `(ts_ns, source_id, source_seq_no)`.
- On violation, ingest returns `CoreError::OrderingViolation`.

## Replay cursor

- `replay_from_start()` starts at ordinal `0`.
- `replay_at(ts_ns)` seeks to the first event with `timestamp >= ts_ns`.
- `ReplayCursor::next_event()` yields `EventRecord` in ingest order.
