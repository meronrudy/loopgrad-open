# Starter Apps

This portfolio is the onboarding surface for engineers evaluating the open-source event kernel from Rust or Python.

## Run Order

Tier 1:
- `replay-lab`
- `determinism-regression`
- `robotics-near-collision`

Tier 2:
- `incident-triage`
- `truth-log-inspector`

## Portfolio Rules

- Every starter family proves one invariant.
- Every family has a Rust and Python variant.
- Every variant consumes the same versioned fixture.
- Every variant emits the same normalized summary shape and canonical digest.
- Runtime outputs are written under `target/starters/`.

## Families

- `replay-lab`: persist, restore, replay, and verify canonical state equivalence.
- `incident-triage`: inspect a temporal boundary around a focus timestamp.
- `truth-log-inspector`: inspect persisted artifacts and verify reconstructability.
- `determinism-regression`: prove repeated execution does not drift.
- `robotics-near-collision`: inspect a safety-relevant event chain around a near-collision.

## Entry Points

- Contract: `starters/starter-spec.md`
- Manifest: `starters/manifest.json`
- Shared fixtures: `starters/common/fixtures/`
- Shared expected summaries: `starters/common/expected/`
- Smoke runner: `scripts/starter_smoke.sh`
