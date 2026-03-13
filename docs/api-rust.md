# Rust API Reference

This file describes the public APIs in `lg-types`, `lg-core`, and `lg-io`.

## lg-types

Types:

- `TimestampNs`, `IngestSeqNo`
- `VertexId`, `EventId`, `EventTypeId`, `AttrBlockId`, `SourceId`
- `AttrValue`
- `AttrSpec`, `AttrType`, `CardinalityRule`, `EventSchema`
- `SchemaRegistry`, `SchemaRegistryError`
- `EventInput`, `EventRecord`, `CanonicalEvent`

Key methods:

- `SchemaRegistry::register(schema) -> Result<(), SchemaRegistryError>`
- `SchemaRegistry::get(name) -> Result<&EventSchema, SchemaRegistryError>`
- `SchemaRegistry::len() -> usize`
- `SchemaRegistry::is_empty() -> bool`
- `SchemaRegistry::all() -> Vec<EventSchema>`
- `SchemaRegistry::validate(schema, vertices_len, attrs) -> Result<(), SchemaRegistryError>`
- `EventRecord::canonical_event() -> CanonicalEvent`
- `EventRecord::canonical_bytes() -> Vec<u8>`
- `EventRecord::compute_hash_hex() -> String`

## lg-core

Types:

- `Store`
- `Query`, `QueryResult`, `EventView`
- `ReplayCursor`
- `CoreError`

Store methods:

- `Store::new() -> Store`
- `Store::len() -> usize`
- `Store::is_empty() -> bool`
- `Store::ingest(input: EventInput) -> Result<EventRecord, CoreError>`
- `Store::record_at(idx: usize) -> EventRecord`
- `Store::replay_from_start() -> ReplayCursor`
- `Store::replay_at(ts_ns: TimestampNs) -> ReplayCursor`
- `Store::query(q: &Query) -> QueryResult`
- `Store::stats_by_type() -> BTreeMap<String, usize>`
- `Store::register_schema(schema: EventSchema) -> Result<(), CoreError>`
- `Store::register_schemas(schemas: Vec<EventSchema>) -> Result<(), CoreError>`
- `Store::register_demo_schemas()`

Query types:

- `Query { start_ns, end_ns, event_type, contains }`
- `QueryResult { events: Vec<EventView> }`
- `EventView { event_id, ts_ns, event_type, vertices }`

Replay cursor:

- `ReplayCursor::seek_time(ts_ns)`
- `ReplayCursor::next_event() -> Option<EventRecord>`
- `ReplayCursor::state_len() -> usize`

Errors:

- `CoreError::Schema(SchemaRegistryError)`
- `CoreError::OrderingViolation`
- `CoreError::EventNotFound`

## lg-io

Types:

- `WalWriter`

Functions:

- `WalWriter::open(path) -> Result<WalWriter>`
- `WalWriter::append(record) -> Result<()>`
- `read_wal_records(path) -> Result<Vec<EventRecord>>`
- `write_store_snapshot(path, store) -> Result<()>`
- `restore_store(path) -> Result<Store>`
- `restore_store_with_schemas(path, schemas) -> Result<Store>`
