# Changelog

All notable changes to this project will be documented in this file.

The format is based on Keep a Changelog and the project uses semantic versioning.

## [Unreleased]

- No unreleased entries.

## [0.1.0] - 2026-03-08

### Added

- Open-source deterministic temporal event kernel in Rust.
- Schema-validated event ingest, canonical hashing, replay cursor, and temporal query APIs.
- WAL and snapshot persistence.
- Python bindings for the event kernel and legacy hyperedge store.
- Fixture-driven demo suite with Rust/Python parity checks.
- Deterministic benchmark suite.
- Starter app portfolio with Rust and Python variants for replay, incident triage, truth-log inspection, determinism regression, and robotics near-collision scenarios.

### Changed

- Release gate now covers starter portfolio tests, starter parity smoke, and standalone Rust starter crate linting.
- Tag release publishing now validates `vX.Y.Z` against package metadata and uses the matching `CHANGELOG.md` section as the GitHub release body.
- Release workflows now publish a deterministic `SHA256SUMS.txt` manifest and use the portable `python` interpreter selection in CI wheel builds.
- Release readiness now smoke-installs both the built wheel and built source distribution in clean virtual environments.
- Local release checks now keep pip cache state inside `target/pip-cache` instead of the host user cache.
- Publish-time release jobs now re-audit downloaded artifacts, and local install smokes run `pip check` after wheel and sdist installs.

### Notes

- This is the initial public OSS release line for the repository.
