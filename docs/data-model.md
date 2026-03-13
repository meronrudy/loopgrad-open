# Data Model

## Event model

An event is the atomic unit of state. Each event is a timestamped hyperedge represented by:

- `ts_ns`: event timestamp in nanoseconds.
- `event_type`: schema name.
- `vertices`: ordered list of participating `VertexId` values.
- `attrs`: typed attribute map.
- `source_id` and `source_seq_no`: source identifiers for ordering.

## IDs

Defined in `lg-types`:

- `TimestampNs` is `u64`.
- `IngestSeqNo` is `u64`.
- `VertexId(u32)`.
- `EventId(u64)`.
- `EventTypeId(u32)`.
- `AttrBlockId(u32)`.
- `SourceId(u32)`.

## Attributes

`AttrValue` supports the following variants:

- `I64(i64)`
- `F64(f64)`
- `Bool(bool)`
- `Str(String)`

Attributes are stored in an `IndexMap<String, AttrValue>` to preserve insertion order.

## Schemas

`SchemaRegistry` validates event inputs against `EventSchema` definitions.

- `CardinalityRule` enforces the number of vertices.
- `AttrSpec` defines attribute type and requiredness.
- Validation fails on unknown schema, cardinality violation, missing required attributes, or type mismatch.

## Canonical events

`EventRecord` includes a computed canonical hash:

- `canonical_event()` produces a stable event representation.
- `canonical_bytes()` serializes the canonical event using bincode.
- `compute_hash_hex()` hashes canonical bytes with blake3.
