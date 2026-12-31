#!/usr/bin/env bash
cd "/home/osiris/voo-programming-language/bench/phase0" || exit 1
N=10000000
T="taskset -c 4"
{ echo "date: $(date -u +%FT%TZ)"; lscpu | grep -E 'Model name|^CPU\(s\)'; rustc --version; wasmtime --version
  /home/osiris/.cache/voo-bench-venv/bin/python -I -c "import duckdb,polars;print('duckdb',duckdb.__version__,'polars',polars.__version__)"
  echo "thp: $(cat /sys/kernel/mm/transparent_hugepage/enabled 2>&1)"
  echo "governor: $(cat /sys/devices/system/cpu/cpu4/cpufreq/scaling_governor 2>&1)"
  echo "single-thread runs pinned to core 4; uptime: $(uptime)"; } > results/env.txt
for s in 1 2 3; do
  $T ./target/release/voo-phase0 $N > results/native_s$s.csv 2>&1
  $T wasmtime run target/wasm32-wasip1/release/voo-phase0.wasm $N > results/wasm_s$s.csv 2>&1
  $T wasmtime run target-simd/wasm32-wasip1/release/voo-phase0.wasm $N > results/wasmsimd_s$s.csv 2>&1
  POLARS_MAX_THREADS=1 $T /home/osiris/.cache/voo-bench-venv/bin/python -I baselines.py $N 1 > results/base1t_s$s.csv 2>&1
done
POLARS_MAX_THREADS=24 /home/osiris/.cache/voo-bench-venv/bin/python -I baselines.py $N 24 > results/base24t.csv 2>&1
echo FIN > results/done.flag
