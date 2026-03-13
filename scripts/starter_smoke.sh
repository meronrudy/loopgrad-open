#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

python3 scripts/validate_starters.py

VENV_DIR="$ROOT_DIR/target/starters/venv"
python3 -m venv "$VENV_DIR"
# shellcheck disable=SC1091
source "$VENV_DIR/bin/activate"

python -m pip install --upgrade pip maturin
python -m maturin develop --manifest-path crates/lg-py/Cargo.toml --release
python -m unittest discover -s starters/tests -p "test_*.py"
python scripts/validate_starters.py --smoke

deactivate
