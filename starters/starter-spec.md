# Starter Spec

## Scope

This spec governs every starter app under `starters/`.

## Required Structure

- `starters/<family>/rust/Cargo.toml`
- `starters/<family>/rust/src/main.rs`
- `starters/<family>/rust/README.md`
- `starters/<family>/python/run.py`
- `starters/<family>/python/README.md`

## Required Runtime Arguments

Every starter executable accepts:

- `--fixture <path>`
- `--output <path>`

## Required Output Contract

Every starter writes one JSON summary with these top-level fields:

- `starter_name`
- `starter_version`
- `fixture_name`
- `success`
- `counts`
- `key_ids`
- `deterministic_flags`
- `details`
- `canonical_digest`
- `notes`

`canonical_digest` is computed from normalized JSON with:

- object keys sorted
- arrays inside `key_ids` sorted
- arrays inside `details` preserved in sequence order
- `canonical_digest` excluded from the hashed payload

## Fixture Contract

Every family uses one immutable, versioned fixture file:

- `starters/common/fixtures/<family>_vN.json`

Fixture top-level fields:

- `fixture_name`
- `fixture_version`
- `schemas`
- `events`
- `config`

Fixture changes are versioned by creating a new file. Existing fixture files are immutable.

## Expected Summary Contract

Every family uses one immutable, versioned expected summary file:

- `starters/common/expected/<family>_vN.summary.json`

The expected summary must be generated from the same fixture version used by the family.

## Invariant Rule

Each family has exactly one invariant sentence in `starters/manifest.json`.

## Dependency Rule

- Rust starters use path dependencies to local workspace crates or `starters/common/rust-support`.
- Python starters use the local `loopgrad` extension installed into a repo-local environment.

## Runtime Output Rule

Tracked starter directories never receive runtime output. Runtime output must go to:

- `target/starters/<family>/<language>/summary.json`

## Validation Rule

`scripts/validate_starters.py` must reject:

- malformed manifest
- missing family pair
- missing fixture
- missing expected summary
- fixture and expected version mismatch
- missing smoke command
- missing output path

## Externalization Rule

Each starter must remain self-contained enough to move into its own repository later without changing its public summary contract.
