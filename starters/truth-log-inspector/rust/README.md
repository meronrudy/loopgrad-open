# truth-log-inspector (Rust)

Invariant: persisted truth artifacts can be inspected and replayed into equivalent visible state.

Run:

```bash
cargo run --quiet --manifest-path starters/truth-log-inspector/rust/Cargo.toml -- \
  --fixture starters/common/fixtures/truth_log_inspector_v1.json \
  --output target/starters/truth-log-inspector/rust/summary.json
```
