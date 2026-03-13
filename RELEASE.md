# Release Readiness Checklist

This repository ships release artifacts only after the automated release checks pass.

## Preconditions

- `Cargo.toml` workspace version matches `pyproject.toml` project version.
- `CHANGELOG.md` contains the release entry for the version being tagged.
- The pushed tag exactly matches the package version as `vX.Y.Z`.
- CI status is green for `ci` and `release-readiness` jobs.
- No pending API-breaking changes unless explicitly versioned.

## Local release gate

Run the full release gate:

```bash
bash scripts/release_check.sh
```

Optional fast Rust-only path:

```bash
bash scripts/release_check.sh --skip-python
```

## What the release gate validates

- Version sync across Rust workspace and Python package metadata.
- Release metadata generation from `CHANGELOG.md` for the current package version.
- Rust formatting, linting, and all-target test coverage.
- Standalone Rust starter crates format/lint coverage.
- Standalone Rust starter crates use committed lockfiles during release checks and smoke runs.
- Python wheel build (`maturin`) and source distribution build (`build`).
- Automated release artifact audit for wheel metadata and required source-distribution contents.
- Deterministic SHA-256 checksum manifest generation for wheel and source-distribution artifacts.
- Clean-environment smoke installs for both the built wheel and the built source distribution.
- `pip check` validation after both wheel and source-distribution installs.
- Package metadata validation (`twine check`).
- Python package cache is redirected into `target/pip-cache` during release checks.
- Python parity demo tests.
- Starter portfolio unit tests.
- Starter manifest validation, Rust/Python parity, and expected-summary smoke checks.

## Tagging convention

- Use semantic version tags: `vX.Y.Z`.
- The tag must match the current package version exactly.
- Pushing a tag matching `v*` triggers `.github/workflows/release.yml`.

## Release workflow outputs

- Platform wheels from `wheel-build` artifacts.
- Source distribution (`.tar.gz`) from `sdist-build` artifact.
- `SHA256SUMS.txt` covering the published wheels and source distribution.
- GitHub release notes generated from the matching `CHANGELOG.md` version section.
- Downloaded release artifacts are re-audited in the publish job before GitHub release creation.

## Post-release verification

- Verify artifact counts and filenames in workflow artifacts.
- Confirm wheel install and `python -m unittest discover -s examples/python -p "test_*.py"` on a clean environment.
- Confirm `python scripts/validate_starters.py --smoke` on a clean environment.
- Confirm the GitHub release exists for the pushed `vX.Y.Z` tag and includes wheels plus source distribution.
