#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

STARTER_MANIFESTS=(
  "starters/common/rust-support/Cargo.toml"
  "starters/replay-lab/rust/Cargo.toml"
  "starters/incident-triage/rust/Cargo.toml"
  "starters/truth-log-inspector/rust/Cargo.toml"
  "starters/determinism-regression/rust/Cargo.toml"
  "starters/robotics-near-collision/rust/Cargo.toml"
)

# Keep build/temp artifacts on workspace storage by default.
# Set LOOPGRAD_USE_SYSTEM_TMPDIR=1 to opt into the host TMPDIR.
if [[ "${LOOPGRAD_USE_SYSTEM_TMPDIR:-0}" != "1" ]]; then
  export TMPDIR="$ROOT_DIR/target/tmp"
fi
mkdir -p "$TMPDIR"
export PIP_CACHE_DIR="$ROOT_DIR/target/pip-cache"
mkdir -p "$PIP_CACHE_DIR"

RUN_PYTHON=1
if [[ "${1:-}" == "--skip-python" ]]; then
  RUN_PYTHON=0
fi

workspace_version="$({ awk -F '"' '
  /^\[workspace.package\]$/ {in_block=1; next}
  /^\[/ && in_block {in_block=0}
  in_block && $0 ~ /^version[[:space:]]*=[[:space:]]*"/ {print $2; exit}
' Cargo.toml; } )"

python_version="$({ awk -F '"' '
  /^\[project\]$/ {in_block=1; next}
  /^\[/ && in_block {in_block=0}
  in_block && $0 ~ /^version[[:space:]]*=[[:space:]]*"/ {print $2; exit}
' pyproject.toml; } )"

if [[ -z "$workspace_version" || -z "$python_version" ]]; then
  echo "failed to read version metadata" >&2
  exit 1
fi

if [[ "$workspace_version" != "$python_version" ]]; then
  echo "version mismatch: workspace=$workspace_version pyproject=$python_version" >&2
  exit 1
fi

echo "version sync check passed: $workspace_version"

echo "generating release notes"
python3 -m scripts.release_metadata \
  --tag "v$workspace_version" \
  --notes-out target/release/release-notes.md

echo "running cargo fmt"
cargo fmt --all -- --check
for manifest in "${STARTER_MANIFESTS[@]}"; do
  cargo fmt --manifest-path "$manifest" --all -- --check
done

echo "running cargo clippy"
cargo clippy --workspace --all-targets --locked -- -D warnings
for manifest in "${STARTER_MANIFESTS[@]}"; do
  cargo clippy --manifest-path "$manifest" --all-targets --locked -- -D warnings
done

echo "running cargo tests"
cargo test --workspace --all-targets --locked --exclude lg-bench
cargo test -p lg-bench --lib --locked

if [[ "$RUN_PYTHON" -eq 1 ]]; then
  VENV_DIR="$ROOT_DIR/target/release-venv"
  python3 -m venv "$VENV_DIR"
  # shellcheck disable=SC1090
  source "$VENV_DIR/bin/activate"

  echo "building python wheel"
  python -m pip install --upgrade pip maturin build twine
  python -m maturin build --manifest-path crates/lg-py/Cargo.toml --release --locked --interpreter python

  echo "building source distribution"
  python -m build --sdist --outdir target/dist .

  echo "generating release checksums"
  python -m scripts.release_artifact_manifest \
    --glob 'target/wheels/*.whl' \
    --glob 'target/dist/*.tar.gz' \
    --output target/release/SHA256SUMS.txt

  echo "auditing release artifacts"
  python -m scripts.audit_release_artifacts

  echo "checking package metadata"
  python -m twine check target/wheels/*.whl target/dist/*

  echo "installing wheel and running python demo tests"
  python -m pip install --force-reinstall target/wheels/loopgrad-*.whl
  python -m pip check
  python -m scripts.smoke_installed_package \
    --expected-version "$workspace_version" \
    --installation-kind wheel
  python -m unittest discover -s examples/python -p "test_*.py"

  echo "running starter portfolio tests"
  python -m unittest discover -s starters/tests -p "test_*.py"
  python -m unittest discover -s scripts/tests -p "test_*.py"
  python scripts/validate_starters.py --smoke

  deactivate

  SDIST_VENV_DIR="$ROOT_DIR/target/sdist-install-venv"
  python3 -m venv "$SDIST_VENV_DIR"
  # shellcheck disable=SC1090
  source "$SDIST_VENV_DIR/bin/activate"

  echo "installing source distribution and running installed-package smoke"
  python -m pip install --upgrade pip
  python -m pip install --force-reinstall target/dist/loopgrad-*.tar.gz
  python -m pip check
  python -m scripts.smoke_installed_package \
    --expected-version "$workspace_version" \
    --installation-kind sdist

  deactivate
fi

echo "release readiness checks passed"
