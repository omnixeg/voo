# Decisions needed from the owner, with a recommended default

Reply with the numbers you accept (for example "accept 1, 2, 4, 5, 6; decide 3 later") and I will treat the rest as open. Every recommendation below is a default I can defend from the measurements in `docs/PHASE0.md` and `docs/PHASE2.md`; none of it is settled until you say so. Figures are copied from those documents (one laptop, 10 to 20% run-to-run noise).

## A. The six decisions at the end of `docs/PLAN.md`

1. **Retire "100x" as a promise; target parity with the best of DuckDB 2.x and Polars 2.x.** Recommended: accept. Measured so far, at one thread each on 1e6 rows, `voo run` took 0.95x of DuckDB's time on group-by, 1.13x on global corr, 1.23x on sort and 1.75x on filter plus top 10. No general speed advantage over DuckDB is established, and the native sort gate (about 1.16x slower than `sort_unstable`) still fails.
2. **Wasm-first or native-first.** Recommended: keep Wasm-first for the library and keep native as the benchmark target. Single-thread Wasm cost on 1e6 rows (min ms, ratio to native): sort 313 vs wasip1 327 (1.05x) vs wasip2 372 (1.19x); group-by 171 vs 216 (1.26x) vs 283 (1.65x); global corr 176 vs 213 (1.21x) vs 276 (1.57x). The wasip1 gap is small; the wasip2 component pays more, mostly in file reading and parsing. Wasm also has no threads here, so the native parallel loader and filter (1.65x to 2.6x) do not apply.
3. **Apache-2.0 WITH LLVM-exception.** Recommended: defer. The patent-grant fit is a legal question nobody verified; only counsel can settle it.
4. **GPU Colab runtime or a larger benchmark machine, or CPU-only for v0.1.** Recommended: CPU-only for v0.1. Nothing built so far needs a GPU, and one CPU-only Colab timing has been run (see `docs/PHASE2.md`).
5. **Narrow, embeddable, pipe-first ASCII kernel language over a general-purpose one.** Recommended: accept. It is what `front/` implements.
6. **Defer streaming, distribution, post-quantum crypto and tiny-LLM support until after v0.1.** Recommended: accept.

## B. Decisions that came up during the build

7. **Grammar: pipe-first (`front/grammar/voo.ebnf`) or the generic imperative one at the repo root (`grammar/voo.ebnf`, left by another session).** Recommended: pipe-first, which matches `docs/PLAN.md`. Nothing in the root files was touched.
8. **May predicate pushdown skip validating values in rows the filter rejects?** Today one malformed value anywhere fails the whole load. At 1% of rows kept, the measured ceiling for skipping the parse was 281 ms of 559 ms at 1 thread on a 2,000,000-row, 7-column CSV. Recommended: keep strict validation (no saving) unless you want an opt-in lazy mode; it changes which files load.
9. **Push `voo-phases-0-2` to `omnixeg/voo`?** Nothing is pushed and `main` is untouched. A backup bundle of the branch exists in your home directory. Recommended: push the branch (not `main`) so the work is not only on this laptop.

   **Pre-push scan (2026-12-31, 68 commits and the current tree):** no private keys, well-known token shapes, credential-like assignments or e-mail addresses were found. The only author identity is `OmniXeg Developer <dev@omnixeg.com>`. Two things to know before publishing: (a) the tree contains absolute `/home/osiris/...` paths in 12 tracked files (scripts, notes, build files), which reveal a username and layout but no secrets; (b) 18 build files (2.1 MB) under a root `target/` directory are tracked, but they come from `main` and `origin/main` (commit `7fcd008`, from the other session, which has no `.gitignore`), not from this branch, and none of this branch's commits touch them. Removing them would be a change to `main`, so it is left for you to decide. The scan was a pattern search, not a formal secret audit.
10. **Next build item.** Open: a macOS or Windows wheel, parallel sort and grouping, Parquet row-group skipping. Recommended: a macOS wheel only if you have a Mac to test on; I would not spend more effort on single-thread speed tuning (four experiments in a row missed their gates).
