# Release Readiness

Release hardening is enforced through one command path shared by CI and local validation.

## Command

```bash
bash scripts/release_check.sh
```

## Checks included

- Rust format/lint/tests over all targets, excluding runtime benchmark executables (`lg-bench` bench targets). `lg-bench` library tests still run.
- Standalone Rust starter crates are format-checked and clippy-checked individually because they are intentionally kept outside the workspace.
- Standalone Rust starter crates are executed with `--locked` and carry their own lockfiles to avoid dependency-resolution drift outside the main workspace.
- Version sync between workspace and Python package metadata.
- Release-facing changelog entry for the tagged version.
- Tag/version validation plus generated release notes sourced from the matching `CHANGELOG.md` entry.
- Python wheel and source distribution builds.
- Deterministic `SHA256SUMS.txt` generation for published artifacts.
- Automated artifact audit verifies wheel metadata plus required source-distribution contents.
- Clean-environment smoke installs validate both the built wheel and the built source distribution as importable packages.
- `pip check` validates dependency graph sanity after both install smoke paths.
- Artifact metadata checks (`twine check`).
- Python demo parity tests.
- Starter portfolio unit tests.
- Starter manifest validation plus Rust/Python starter parity smoke.
- Python build/test steps run inside `target/release-venv` (workspace-local virtualenv) to avoid host site-packages drift.
- Temporary build artifacts are directed to `target/tmp` by default.
- Python package downloads/build cache are directed to `target/pip-cache` during release checks.

## CI wiring

- `.github/workflows/ci.yml` includes a `release-readiness` job that runs `scripts/release_check.sh`.
- `.github/workflows/release.yml` runs the same gate before creating release artifacts on tag pushes.
- On tag pushes, `.github/workflows/release.yml` verifies the pushed tag matches the package version, renders the release body from `CHANGELOG.md`, generates `SHA256SUMS.txt`, re-audits the downloaded artifacts, and publishes a GitHub release with the built wheel and source distribution artifacts.
