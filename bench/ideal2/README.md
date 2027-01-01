# Ideal fused group-by prototype, version 2 (2027-01-01)

Same shape and limits as `bench/ideal/` (memory-mapped CSV `s,g,k`, in-place parsing, per-thread hash tables, no quoting, nulls, other types or multi-key groups), with two changes: the merge is hash-partitioned and parallel (tables store their hashes), and integers are formatted by hand. Run: `python gen.py t.csv`, `cargo build --release`, `python check.py` (needs `duckdb`). Results and limits: `docs/PHASE2.md`.
