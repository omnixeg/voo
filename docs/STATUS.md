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
- Not built: Parquet input; a Wasm component with a custom WIT interface (a WASI command component exists); parallel sort and grouping; predicate pushdown into the scan (measured in PHASE2.md; blocked on an error-semantics decision); string functions; a manylinux or non-Linux wheel.
- Tried and reverted: parallel aggregation (correct, no speedup); reserving capacity when concatenating loader chunks (no speedup, and the leak check then failed).
- 103 claims across the research reports are still marked UNVERIFIED; 120 sampled claims were fact-checked (114 confirmed).

## Decisions waiting for you
1. Grammar: pipe-first (`front/grammar/voo.ebnf`) or the generic one (`grammar/voo.ebnf`).
2. The six owner decisions at the end of `docs/PLAN.md`. Decision 2 (Wasm-first or native-first) can use the Phase 0 and wasip2 numbers.
3. Whether to push the branch to `omnixeg/voo`.
4. Next build item: parallel grouping, Parquet, or a custom WIT interface.

## Commits on this branch
Run `git log --oneline main..HEAD` for the current list. It is not copied here because each commit that updated this file would make the copy stale.
