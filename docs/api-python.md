# Python API Reference

The Python module name is `loopgrad`. Two classes are exposed: `PyStore` (event kernel) and `TemporalHypergraph` (legacy hyperedge store). All errors surface as `ValueError`.

## PyStore

Constructor:

- `PyStore()`

Methods:

- `register_schema(schema_dict) -> None`
  - `schema_dict` keys: `name`, `cardinality`, `attrs`.
  - `cardinality` keys: `kind` plus `value`, `min`, or `max` depending on kind.
  - Supported `attr_type` values: `i64`, `f64`, `bool`, `str`.

- `register_schemas(schema_list) -> None`

- `ingest(events) -> int`
  - `events`: list of dicts with keys `ts_ns`, `source_id`, `source_seq_no`, `event_type`, `vertices`, `attrs`.
  - `attrs` values map to `bool`, `int`, `float`, or `str`.
  - Returns total event count after ingest.

- `query(start_ns=None, end_ns=None, event_type=None, contains=None) -> str`
  - Returns JSON string of `QueryResult` with `events` array.
  - Each event object contains `event_id`, `ts_ns`, `event_type`, `vertices`.

- `stats_by_type() -> str`
  - Returns JSON string of a map from event type to count.

- `write_snapshot(path) -> None`
  - Writes a JSON snapshot containing registered schemas and event records.

- `from_snapshot(path) -> PyStore`
  - Classmethod. Restores a store from a snapshot written by `write_snapshot`.

- `write_wal(path) -> None`
  - Writes the current canonical event sequence to a WAL file.

Module functions:

- `read_wal(path) -> list[dict]`
  - Returns JSON-serializable event records with `event_id`, `ingest_seq_no`, `canonical_hash_hex`, and `input`.

## TemporalHypergraph (legacy)

Constructor:

- `TemporalHypergraph()`

Methods:

- `upsert_node(label: str) -> int`
- `node_id(label: str) -> Optional[int]`
- `node_label(node_id: int) -> Optional[str]`

- `add_edge(relation, sources, targets, valid_from, valid_to=None, attributes=None) -> int`
  - `sources` and `targets` are lists of node ids.
  - `attributes` is a string-to-string map.

- `connect_by_label(relation, source_labels, target_labels, valid_from, valid_to=None, attributes=None) -> int`
  - Labels are created if missing.

- `neighbors_at(node_id, at) -> list[int]`

- `query(relation=None, node_id=None, at=None, limit=None) -> list[dict]`
  - Each dict includes: `id`, `relation`, `sources`, `targets`, `source_labels`, `target_labels`, `valid_from`, `valid_to`, `attributes`.

- `node_count() -> int`
- `edge_count() -> int`
