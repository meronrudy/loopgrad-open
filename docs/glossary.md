# Glossary

- Attribute: A typed key-value entry attached to an event.
- Canonical event: Stable representation of an event used for hashing.
- Deterministic replay: Reconstruction of state from canonical ingest order.
- Event: Timestamped hyperedge with vertices and attributes.
- Event kernel: The deterministic in-memory engine implemented in `lg-core`.
- Hyperedge: Relationship connecting any number of vertices.
- Ingest order: The sequence enforced by `(ts_ns, source_id, source_seq_no)`.
- Membership arena: Contiguous storage of event vertices referenced by ranges.
- Replay cursor: Iterator that replays events in ingest order.
- Schema registry: Validator that enforces event type definitions.
- Truth log: Append-only WAL of canonical event records.
