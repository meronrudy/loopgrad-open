# determinism-regression (Rust)

Invariant: repeated execution over identical fixtures yields identical normalized summaries and digest.

Run:

```bash
cargo run --quiet --manifest-path starters/determinism-regression/rust/Cargo.toml -- \
  --fixture starters/common/fixtures/determinism_regression_v1.json \
  --output target/starters/determinism-regression/rust/summary.json
```
