# replay-lab (Rust)

Invariant: persisted and restored state yields the same canonical summary as fresh execution.

Run:

```bash
cargo run --quiet --manifest-path starters/replay-lab/rust/Cargo.toml -- \
  --fixture starters/common/fixtures/replay_lab_v1.json \
  --output target/starters/replay-lab/rust/summary.json
```
