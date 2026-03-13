# determinism-regression (Python)

Invariant: repeated execution over identical fixtures yields identical normalized summaries and digest.

Run:

```bash
python starters/determinism-regression/python/run.py \
  --fixture starters/common/fixtures/determinism_regression_v1.json \
  --output target/starters/determinism-regression/python/summary.json
```
