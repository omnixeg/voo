# Ideal fused group-by prototype (2027-01-01)

A throwaway lower bound, not part of the engine. It memory-maps a CSV of the shape `s,g,k` (string key, integer key, integer value), splits it into newline-aligned ranges, parses in place without per-field allocation, aggregates `count` and `sum(k)` per group in one pass with a per-thread open-addressing table, merges serially, sorts and writes. It does not handle quoting, nulls, other types or multi-key groups.

Run: `python gen.py t.csv` (needs numpy and pandas; writes 1M rows, a 44.5 MB file), `cargo build --release`, then `python check.py` (needs `duckdb`; it first compares the output with DuckDB's, then times 7 runs at 1 and 8 threads). Results and limits are in `docs/PHASE2.md`.
