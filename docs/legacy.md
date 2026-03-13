# Legacy Hyperedge Engine

The legacy engine lives in `crates/core` and exposes a hyperedge-centric store. It is maintained for backward compatibility and is not the event kernel.

## Behavior

- Nodes are identified by labels and assigned numeric ids.
- Hyperedges store `sources`, `targets`, `relation`, and a validity window.
- Temporal validity is enforced by `valid_from` and optional `valid_to`.
- Query filters by relation, node membership, and active timestamp.

## Boundaries

- The legacy engine has its own in-memory state and does not share storage with the event kernel.
- The legacy Python API is `TemporalHypergraph` and is separate from `PyStore`.
- Persistence in `lg-io` targets the event kernel only.
