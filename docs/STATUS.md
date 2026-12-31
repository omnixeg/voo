# Voo project status (2026-12-31)

Branch `voo-phases-0-2` holds 33 local commits on top of `main` (7fcd008). Nothing is pushed. Two designs exist side by side: the pipe-first one in `front/` (follows `docs/PLAN.md`) and the generic imperative one another session left in the repo root (`grammar/voo.ebnf`, `src/main.rs`). Which one wins is undecided; this branch does not touch the root files.

## Where things are
| Path | What |
|---|---|
| `docs/research/` | 24 research reports (6 sections each); checks in `docs/verify/` |
| `docs/PLAN.md` | synthesis, roadmap, benchmark plan, six owner decisions |
| `bench/phase0/` | Phase 0 kernels (native and wasm) vs DuckDB and Polars; `reproduce.sh` |
| `front/` | pipe-first front end, executor, Arrow export, wasm builds, Python wheel; `front/README.md` |
| `docs/PHASE0.md`, `PHASE1.md`, `PHASE2.md` | measurements, tests and limits per phase |

## Try it
```
cd front && cargo build --release
./target/release/voo run examples/report.voo
```
Tests: `cd front && cargo test`, plus `tests/*.py` (need a Python env with duckdb, polars, pyarrow, numpy, pandas).

## Verified state
All of the following passed on a fresh `git archive` export of commit ac6007f (later commits, if any, only changed docs): clippy clean; 20 Rust tests in `front` and 7 in `bench/phase0`; `nulls.py` 32 (includes `mutate`, `is_null` and expression aggregates), `e2e.py` 12, `distributions.py` 40, `threads_parity.py` 40, `quoted.py` 10, `arrow_ffi.py` 13 and `pycapsule.py` 8 (both also under glibc heap checking), `wasm_parity.py` 10, installed-wheel test 5. Fixtures: 23 valid and 35 invalid programs. Research URLs: 393 of 403 resolve, 8 are GitHub API rate limits, 2 are extraction artifacts.

## Honest limits
- No general speed advantage over DuckDB is established. On 1e6 rows at one thread each, `voo run` took 0.95x of DuckDB's time on group-by, 1.13x on global corr, 1.23x on sort and 1.75x on filter + top 10; ratios carry 10 to 20% noise (one laptop, browser open). The earlier Phase 0 hypothesis that a hand-written radix sort beats a comparison sort did not hold: the best variant is about 1.16x the time of Rust `sort_unstable`.
- Not built: Parquet input; quoted fields containing newlines; a Wasm component with a custom WIT interface (a WASI command component exists); parallel sort and grouping; predicate pushdown into the scan; string functions; a manylinux or non-Linux wheel.
- Tried and reverted: parallel aggregation (correct, no speedup); reserving capacity when concatenating loader chunks (no speedup, and the leak check then failed).
- 103 claims across the research reports are still marked UNVERIFIED; 120 sampled claims were fact-checked (114 confirmed).

## Decisions waiting for you
1. Grammar: pipe-first (`front/grammar/voo.ebnf`) or the generic one (`grammar/voo.ebnf`).
2. The six owner decisions at the end of `docs/PLAN.md`. Decision 2 (Wasm-first or native-first) can use the Phase 0 and wasip2 numbers.
3. Whether to push the branch to `omnixeg/voo`.
4. Next build item: parallel grouping, Parquet, or a custom WIT interface.

## Commits on this branch
- d4ded20 Bring PHASE1 limits and PHASE2 test totals up to date
- b9459dd Fix wording of the pushdown description in the mutate section
- 6379d1a Add mutate stage for computed columns, with DuckDB cross-checks and a validity-mask mutation check
- e9190fb Fix prose ratios in the post-nulls speed section to match its table
- f260184 Re-run speed comparison after nulls: no measurable cost; still no general advantage over DuckDB
- 04b0a18 Arrow leak check: compare runs 40 and 70 after the allocator plateau; verified against a seeded leak
- 9a4e97d Make the Arrow leak check robust: 30 runs, run 10 vs 30, 100 MB; verified against a seeded leak
- 3fb7681 Add is_null and coalesce in expressions; fix projection pushdown for call arguments
- cae41ce Add nulls: validity masks, three-valued filters, nulls-last sort, null group key, Arrow validity
- d122a44 Add front README and runnable examples (every documented command was run)
- 8a29914 Record reverted parallel aggregation (correct but no speedup); keep 16 aggregate parity checks
- 5673687 Aggregation: flat group layout (1M-group count 1.34x faster, others unchanged within noise)
- 6b4ab50 Fix prose ratios in the speed re-run section to match the table
- ab973f9 Re-run voo vs DuckDB speed comparison on the parallel loader and filter
- 85d9017 Parallelise filter evaluation on native builds with parity tests
- ba1e2ef Correct URL check totals: cudf feed OK on retry, 2 failing (both extraction artifacts)
- d268674 Regenerate URL check from current reports: 391 of 403 OK, 8 GitHub API rate limits, 3 failing (2 extraction artifacts)
- 9e01dd8 Regenerate per-report URL check output (previous file was empty)
- dafa043 Track per-report URL check output
- b1308c5 Ignore research and verification worker logs
- ac97c51 Package the Python wrapper as a wheel with the bundled library, with an installed-wheel test
- e679ba4 Record where the wasip2 slowdown is (file read path, not startup)
- 486fe0a Record wasm32-wasip2 component build, parity and speed
- 239e659 Phase 0: fix two clippy warnings in radix passes
- 9c8c0d8 Phase 0: test radix digit widths 10-16 bits; 11-bit remains best, sort gate still fails
- dd0552c Record unquoted-path cost of quoted CSV support
- 7b3c613 Support quoted CSV fields (no embedded newlines) with cross-checks
- ae4873f Untrack scratch artifacts and bytecode
- 1b4ce46 Phases 1-2: pipe-first front end, executor, Arrow C stream export, wasm build
- 759a53e Phase 0: native and wasm kernels benchmarked against DuckDB and Polars
- d215d3a Add 24 research reports, synthesis plan and verification
