# Voo project status (2026-12-31)

Branch `voo-phases-0-2` holds 50 local commits on top of `main` (7fcd008). Nothing is pushed. Two designs exist side by side: the pipe-first one in `front/` (follows `docs/PLAN.md`) and the generic imperative one another session left in the repo root (`grammar/voo.ebnf`, `src/main.rs`). Which one wins is undecided; this branch does not touch the root files.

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
**Latest full check:** a fresh `git archive` export of commit c3b332b was built from scratch and passed (it includes the opt-in `VOO_LAZY_VALIDATE` and `VOO_PQ_SKIP` modes; the scripts under `bench/phase0/` and `tools/` that were edited to drop absolute paths were only syntax-checked, see the limits below; `wasm_lazy.py` (9 checks) covers the lazy setting under Wasm and is part of the fresh-export script): clippy 0 warnings in `front` (default, `parquet`, `parquet-zstd`, `parquet-codecs`) and in `bench/phase0`; 20 Rust tests in `front` (default and `parquet`) and 7 in `bench/phase0`; `count_only.py` 5, `vec_diff.py` 10, `nulls.py` 32, `e2e.py` 12, `distributions.py` 0 failures, `threads_parity.py` 40, `quoted.py` 9, `quoted_nl.py` 21, `strfn.py` 46, `topk.py` 36, `group_diff.py` 26, `radix_diff.py` 22, `global_diff.py` 42, `psort_diff.py` 96, `lazy_diff.py` 43, `strsort_diff.py` 42 (also seeds 7 and 13 on the fresh export of c3b332b), `move_diff.py` (43 checks per seed; it needs a pre-change binary like select_diff, so it is not in the fresh-export script; run on the fresh exports of 1856279 and c3b332b at seeds 1 and 7 against a binary built from 987b6f5, 0 failures), `select_diff.py` (not in the fresh-export script: it compares against the pre-change binary, built from commit 91847f2, which is not kept in the repo; run on the fresh exports of ac127c0, 1856279 and c3b332b at seeds 1 and 7, 0 failures, 37 checks at seed 1), `pskip_diff.py` 71 (run with the `parquet` binary), `wasm_lazy.py` 9, `wasm_pskip.py` 7, `wasm_zstd.py` 15 (zstd Parquet in a zig-cc-built Wasm binary, run under wasmtime), `wasm_codecs.py` 29 (gzip, lz4, brotli and a mixed-codec file, native and Wasm), `arrow_ffi.py` 13, `pycapsule.py` 8, `wasm_parity.py` 10, `parquet.py` 85 (with the zstd and codecs binaries), `wit_component.py` 75. The manylinux wheel was checked separately in a glibc 2.28 container (see PHASE2.md); `wheel_test.py` (5 checks) was run separately on fresh exports of commits 71e3505, 1387f4a and c2ac063: the host-built wheel was installed into a new venv and passed all 5; with the wheel uninstalled the same test fails (control). The paragraph below is the older record from commit ac6007f, kept for its details; later code commits are covered by this paragraph: clippy clean; 20 Rust tests in `front` and 7 in `bench/phase0`; `nulls.py` 32 (includes `mutate`, `is_null` and expression aggregates), `e2e.py` 12, `distributions.py` 40, `threads_parity.py` 40, `quoted.py` 10, `arrow_ffi.py` 13 and `pycapsule.py` 8 (both also under glibc heap checking), `wasm_parity.py` 10, installed-wheel test 5. Fixtures: 23 valid and 35 invalid programs. Research URLs: 393 of 403 resolve, 8 are GitHub API rate limits, 2 are extraction artifacts.

## Honest limits
- No general speed advantage over DuckDB is established. On 1e6 rows at one thread each, `voo run` took 0.95x of DuckDB's time on group-by, 1.13x on global corr, 1.23x on sort and 1.75x on filter + top 10; ratios carry 10 to 20% noise (one laptop, browser open). The earlier Phase 0 hypothesis that a hand-written radix sort beats a comparison sort did not hold: the best variant is about 1.16x the time of Rust `sort_unstable`.
- Parquet: snappy and uncompressed by default; zstd and gzip/lz4/brotli behind opt-in features. Not built: parallel sort and parallel grouping (a radix ordering of the output groups was tried and reverted: 1.08x against a 1.10x gate); Parquet row-group skipping by default (an opt-in `VOO_PQ_SKIP=1` mode exists, see PHASE2.md); default predicate pushdown into the scan (an opt-in `VOO_LAZY_VALIDATE=1` mode exists, see PHASE2.md; making it the default would change which files load and is your decision); a non-Linux wheel (a manylinux_2_28 x86_64 wheel builds with `front/python/build_manylinux.sh`).
- Tried and reverted: parallel aggregation (correct, no speedup); fewer radix passes for narrow key ranges (1.05x, gate 1.25x); skipping the counting sort for global aggregates (1.04x, gate 1.08x); parallel Parquet row-group decoding (1.19x at default threads, gate 1.40x, slower at 1 thread); parallel radix sort (0.97x at default threads, gate 1.25x); parallel Parquet row-group decoding (1.19x at default threads, gate 1.40x, and slower at 1 thread); radix ordering of output groups (1.08x at 1M groups, gate 1.10x); reserving capacity when concatenating loader chunks (no speedup, and the leak check then failed). 8-byte string hasher and rank-based string sort (group-by 0.85x, sort 1.35x against a 1.40x gate).
- `bench/phase0/gen_report.py` cannot regenerate `docs/PHASE0.md`: replaying its section replacements on the document fails at `swap("## Sort follow-up", "## Correlation accuracy")`. The cause, confirmed only by that replay: the document lists `## Correlation accuracy` before `## Sort follow-up`, but an earlier replacement removes everything between `## Wasm vs native` and `## Sort follow-up`, including that heading. It fails the same way with the version from before the path change. The tables in `PHASE0.md` are intact; the section order was probably changed after the script was written (not confirmed). The path edits to this and four other scripts (no hard-coded absolute home-directory path) were checked for syntax and for the directory they resolve, but none was run end to end.
- 103 claims across the research reports are still marked UNVERIFIED; 120 sampled claims were fact-checked (114 confirmed).

## Decisions waiting for you
A one-page version with recommended defaults is in `docs/DECISIONS.md`.
1. Grammar: pipe-first (`front/grammar/voo.ebnf`) or the generic one (`grammar/voo.ebnf`).
2. The six owner decisions at the end of `docs/PLAN.md`. Decision 2 (Wasm-first or native-first) can use the Phase 0 and wasip2 numbers.
3. Whether to push the branch to `omnixeg/voo`.
4. Whether pushdown may skip validating values in rejected rows (PHASE2.md, predicate pushdown section).
5. Next build item. Parquet (feature `parquet`, `parquet-zstd`), string functions, top-k, quoted newlines, the WIT component and the manylinux wheel now exist; open: a macOS or Windows wheel, parallel grouping, Parquet row-group skipping.
6. The Colab CLI is signed in and two CPU timings were run (see the last two sections of PHASE2.md; the first is not a fair head-to-head, the second is like-for-like with matching outputs: voo faster on sort, level on group-by, slower on corr and filter + top 10). Typing `! colab sessions` does not work for signing in again: it aborts at the code prompt. Use a background `colab sessions` fed from a named pipe, or `colab --auth=adc`.

## Commits on this branch
Run `git log --oneline main..HEAD` for the current list. It is not copied here because each commit that updated this file would make the copy stale.
