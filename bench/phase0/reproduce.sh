#!/usr/bin/env bash
# Rebuild everything and rerun all Phase 0 measurements. Requires: rust >= 1.101 with wasm32-wasip1, wasmtime, taskset,
# and a venv at ~/.cache/voo-bench-venv with duckdb polars pandas numpy pyarrow. Close other heavy programs first.
set -euo pipefail
cd "$(dirname "$0")"
cargo test --release -q
cargo build --release -q
cargo build --release --target wasm32-wasip1 -q
RUSTFLAGS="-C target-feature=+simd128" cargo build --release --target wasm32-wasip1 --target-dir target-simd -q
rm -rf results; mkdir results
"$HOME/.cache/voo-bench-venv/bin/python" -I crosscheck.py
./run_all.sh
python3 -I summarize.py results | tee results/summary.txt
python3 -I gen_report.py
