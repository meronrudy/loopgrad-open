.PHONY: fmt lint test test-all py-test check release-check bench-quick bench-full bench-callgrind bench-python bench-smoke starters-smoke

fmt:
	cargo fmt --all -- --check

lint:
	cargo clippy --workspace --all-targets -- -D warnings

test:
	cargo test --workspace

test-all:
	cargo test --workspace --all-targets --exclude lg-bench
	cargo test -p lg-bench --lib

py-test:
	python3 -m unittest discover -s examples/python -p "test_*.py"

check: fmt lint test-all py-test

release-check:
	bash scripts/release_check.sh

bench-quick:
	bash scripts/benchmark.sh quick

bench-full:
	bash scripts/benchmark.sh full

bench-callgrind:
	bash scripts/benchmark.sh callgrind

bench-python:
	python3 -m examples.python.benchmarks.bench_python --mode quick

bench-smoke:
	bash scripts/benchmark_smoke.sh

starters-smoke:
	bash scripts/starter_smoke.sh
