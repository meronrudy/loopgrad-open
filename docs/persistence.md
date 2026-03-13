# Persistence

## Write-ahead log (WAL)

The WAL is append-only and stores length-prefixed bincode records.

Format per record:

- `u32` little-endian length
- `len` bytes of bincode-serialized `EventRecord`

`WalWriter::append` serializes and flushes each record synchronously.

## Snapshot

Snapshots are JSON objects written with `serde_json`:

- `schemas`: array of `EventSchema`
- `records`: array of `EventRecord`

`restore_store` also accepts the older JSON array-of-records snapshot format for backward compatibility.

## Restore behavior

`restore_store` reads the snapshot, registers the embedded schemas, and replays each `EventRecord.input` into a new `Store`.

`restore_store_with_schemas` overrides embedded schemas and replays the stored event inputs against an explicit schema set.

## Determinism

- WAL and snapshot outputs are derived from canonical event order.
- Replaying the same event input sequence yields identical in-memory state.
