# incident-triage (Rust)

Invariant: temporal boundary inspection around timestamp `T` is deterministic and stable.

Run:

```bash
cargo run --quiet --manifest-path starters/incident-triage/rust/Cargo.toml -- \
  --fixture starters/common/fixtures/incident_triage_v1.json \
  --output target/starters/incident-triage/rust/summary.json
```
