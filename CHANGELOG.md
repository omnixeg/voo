# Changelog

All notable changes to Voo are recorded here, newest first. Format: Keep a Changelog. Voo is pre-release (0.0.1); there are no tagged releases yet. Speed figures are medians on one laptop (1M rows, 1 thread unless stated) and come from `docs/PHASE2.md`, which also records every experiment that was tried and reverted.

## [Unreleased] - 2026-12-31

### Verification
- Last fully verified commit: `847f45f` (fresh `git archive` export: every suite passed; `merge_diff`, `arena_diff`, `select_diff`, `move_diff` and `csv_out_diff` also passed at seeds 1 and 7). Later commits change docs only.
- Update 2027-01-01: the last fully verified commit is now `ce35b31` (fresh `git archive` export: 31 result lines, none failing, clippy 0; the seeds-1-and-7 reruns were not repeated). Later commits are docs only.

### Measured
- Colab DuckDB comparison (2027-01-01; Xeon 2-core VM, DuckDB 1.3.2, 1M rows, median of 5 interleaved runs, outputs identical; a different machine and DuckDB version from the laptop table; a single run). voo/DuckDB at 1 and 2 threads: string group-by 1.47x / 1.37x, string sort 0.42x / 0.43x, contains filter 1.27x / 1.32x, int group-by 0.91x / 0.72x, int sort 1.03x / 1.01x. The first attempt lost its connection and produced nothing; this is the retry. The string-sort ratio is not read as a win because DuckDB's time on this VM is far above its laptop time and the cause is not separated; see `docs/PHASE2.md`.
- `front/README.md` and `docs/STATUS.md` no longer call the Colab section the current DuckDB comparison or say no Colab run has been done.
- Tried and not built (2027-01-01): a compact key table for string key coding was 1.5x (mixed 101k keys) and 1.9x (1M unique keys) faster in an isolated prototype but 0.72x-0.85x on 1,000 keys, past the pre-set 0.95x limit, so it was not built. Run inside the engine in a throwaway export it was only 1.01x-1.02x faster on 101k keys (bar 1.10x), so the gate failed in both repetitions and nothing was changed in the repo. See `docs/PHASE2.md`.

### Tests
- `hugealloc`: the 2 MiB alignment arithmetic is now a pure function (`trim_plan`) with a test on synthetic misaligned addresses. Before this, a seeded bug (aligning to 4096) passed every allocator test. The kernel-side `munmap` of the trimmed ranges on a misaligned mapping is still untested. See `docs/PHASE2.md`.

### Added
- `front/web/`: a JavaScript package skeleton (`package.json`, `build.sh`, `index.mjs` exporting `check` and `runFiles`, `test.mjs`, README) over the jco-transpiled component. `node test.mjs <native voo>` passes 9 of 9 checks in Node (equal to native disk runs, missing file, `write` refused, diagnostics). Not published; it is part of the fresh-export script (built from the fresh component); no browser, bundler or worker test for the package itself.
- Mixed sort directions: `sort(region, desc(price))` and `asc(col)` give a key its own direction; `desc: true` still applies to every unwrapped key, so existing programs are unchanged (`sortmix_diff.py`: 48 checks per seed against a Python oracle and the pre-change binary; 3 new invalid and 1 new valid fixtures). The syntax is my proposal, recorded in `docs/DECISIONS.md` for you to accept or change. With the README documenting it, a small model got the mixed-direction task right 12 of 12 times, but the README's example is nearly that task's answer, so that alone is weak evidence (0 of 24 before); a second task over different columns (`qty` ascending, `price` descending) also scored 12 of 12.
- `voo_front::run_in_memory(source, files)`: runs a program on file contents passed in memory (no disk access, `write` and Parquet refused), as the first step toward a browser build. Exposed in the WIT component as `run-files(source, files)` (10 checks in `wit_memory.py` under wasmtime). Transpiled with `jco` 1.44.0 it was called from Node and matched the native disk run (`front/tests/jco_node.mjs`); a headless Chrome test (`front/tests/browser_chrome.sh`, tiny input, no timing) also matched native; on 1M rows (44.5 MB) in headless Chrome 158 four queries matched native and took 1.06x-1.38x of native single-thread time (one run); no other-browser test or npm package yet. On 1M rows the component in Node took 0.93x-1.37x of native single-thread time with identical outputs (not like for like; see PHASE2.md). Disk-path load speed unchanged within noise (the original speed gate missed once at 1.087x; a stricter follow-up gate chosen after that passed at worst 1.041x).
- `StrVec`: string columns stored as one byte buffer plus offsets instead of one `String` per value (string sort 1.35x, string group-by 1.22x, `contains` filter 1.29x-1.31x faster; integer paths unchanged).
- Parallel merge of CSV chunks: each worker copies its chunk into a disjoint slice of the final column (8-thread load 1.13x-1.17x, string load 1.40x-1.46x faster).
- Differential tests kept from this work: `select_diff`, `move_diff`, `strsort_diff`, `arena_diff`, `merge_diff`, `sortpar_diff`, `read_diff`, `radixnarrow_diff`, `csv_out_diff`, `hash_diff` (several compare against a pre-change binary that is not kept in the repo; see `docs/STATUS.md`).
- `bench/vs_duck.py` (voo against DuckDB on five queries, `BENCH_T` sets the thread count).

### Changed
- Docs: `docs/STATUS.md` stale claims corrected (parallel sort exists, push settled, old ratios flagged); `front/README.md` gains "Web and in-memory use" and "Performance notes" sections.
- `front/README.md` gains a "Common mistakes" section (statement `;`, `==`, named aggregates, one `sort` with one `desc` for all keys; mixed sort directions are not supported). A draft of it raised a small model's correct answers on three tasks from 8 to 13 of 24 and cut invalid ones from 15 to 4; the final wording was not re-measured.
- The `voo` binary on Linux uses a huge-page allocator for buffers of 4 MiB or more (`MADV_HUGEPAGE`): 1M-row int sort 1.64x-1.68x faster at 1 thread and 1.99x-2.12x at 8 threads, 8-thread load 1.28x-1.33x, string group-by 1.53x-1.54x, no case slower, peak memory unchanged. Measured with THP set to `madvise`; it was up to 1.10x slower than the system allocator when THP was disabled, so it now probes once and falls back to the system allocator when THP is unusable (with THP disabled per process: at most 1.03x slower, three repetitions); the 2 MiB alignment path was untested when this was written (update 2027-01-01: its arithmetic is now tested, see Tests below).
- Integer sorts whose keys span less than 2^32 use 8-byte (key, row) pairs and only the radix passes the span needs: int sort 1.11x-1.12x faster at 1 thread; wider keys use the old path.
- CSV output is formatted by several threads, one row range each, and joined in order: 8-thread int sort with full output 1.28x-1.33x, string sort 1.17x faster; 1-thread output unchanged.
- Large CSV files (1 MiB or more, more than one thread, Unix) are read and UTF-8 validated by several threads, with a serial fallback on any failure: 8-thread load 1.24x-1.25x, string load 1.22x-1.23x faster; 1-thread load unchanged.
- Sorts with a string key (and multi-key sorts) use a stable parallel merge sort for 65,536 rows or more: 8-thread string sort 1.68x, two-key sort 1.75x-1.78x faster; 1-thread and integer sorts unchanged.
- `select` moves columns out of the owned table instead of cloning them (string select 1.55x faster).
- `filter` and a plain `limit` move string values instead of cloning them (1.12x-1.17x faster on strings).
- A sort with one string key and no nulls compares strings directly (1.16x-1.17x faster).

### Tried and reverted (details and numbers in `docs/PHASE2.md`)
- Release profile with fat LTO and `codegen-units = 1` (speed gate missed: only 2 of 5 queries 1.05x faster; the binary was 18% smaller, which was not gated), owned gather for sort and top-k, buffered `to_csv`, a custom string hasher (1.8x-1.9x slower than SipHash even in isolation), reserving column size before the chunk merge, a hand-written CSV integer parser prototype (not built).
- Parallel file read and UTF-8 check: prototype 1.40x faster against a 1.50x bar, not built.
- Parallel string key coding for group-by: prototype 1.20x faster on 101k keys against a 1.50x bar, not built.
- Wyhash-style string hasher for group-by key coding: 1.94x faster than SipHash in an isolated prototype but 1.00x and 0.98x in the engine against a 1.08x gate; reverted, cause unexplained. A follow-up diagnostic showed the hasher made key coding slower in the engine (77.9 ms against 65.8 ms), so hashing is not the bottleneck there.

### Known gaps
- Latest DuckDB comparison (847f45f, outputs identical, voo / DuckDB; THP `madvise`). 1 thread: string group-by (101k groups) 1.61x, string sort 0.98x, string contains filter 1.66x, int group-by (1000 groups) 1.26x, int sort 0.79x. 8 threads: string group-by (101k groups) 2.67x, string sort 1.77x, string contains filter 1.81x, int group-by (1000 groups) 1.59x, int sort 1.08x. Clear wins (below 0.9): int sort at 1T. See PHASE2.md.
- Agent use measured once: a small LLM given only the README wrote a valid query on 19 of 24 attempts and a correct one on 18 (pandas oracle); the commonest failure was a missing final `;`, for which `check --json` already offers a machine-applicable fix and `check --fix` repairs it A second sample of 36 attempts measured the repair loop: as written 23 valid and 22 correct; after `check --fix` 28 and 26; after one retry that shows the model the checker message 35 and 32 (one small model, indicative only; valid answers can still be wrong). See PHASE2.md. See PHASE2.md.
- No browser/JavaScript package, server mode, MCP server or LLM tool definitions yet; what exists and the candidate next steps are in `docs/WEB.md`.
- After the huge-page allocator (outputs identical, voo / DuckDB; THP `madvise`). 1 thread: string group-by (101k groups) 1.82x, string sort 0.90x, string contains filter 1.62x, int group-by (1000 groups) 1.32x, int sort 0.75x. 8 threads: string group-by (101k groups) 2.47x, string sort 1.32x, string contains filter 1.69x, int group-by (1000 groups) 1.51x, int sort 0.99x. Faster than DuckDB: string sort at 1T, int sort at 1T, int sort at 8T. See PHASE2.md.
- After the narrow radix sort (outputs identical, voo / DuckDB). 1 thread: string group-by (101k groups) 2.76x, string sort 1.27x, string contains filter 2.61x, int group-by (1000 groups) 1.97x, int sort 1.15x. 8 threads: string group-by (101k groups) 3.06x, string sort 2.12x, string contains filter 1.94x, int group-by (1000 groups) 2.28x, int sort 1.80x. See PHASE2.md.
- At 8 threads each, after the parallel `to_csv` (e650f70, outputs identical): string group-by (101k groups) 2.81x, string sort 2.08x, string contains filter 2.15x, int group-by (1000 groups) 2.44x, int sort 2.50x (voo / DuckDB). See PHASE2.md.
- At 8 threads each, after the parallel read (29e88b7, outputs identical): string group-by (101k groups) 3.28x, string sort 2.35x, string contains filter 2.04x, int group-by (1000 groups) 2.02x, int sort 2.59x (voo / DuckDB). See PHASE2.md.
- At 8 threads each, after the parallel sort (c71b2cd, outputs identical): string group-by (101k groups) 3.37x, string sort 2.51x, string contains filter 2.24x, int group-by (1000 groups) 2.54x, int sort 3.20x (voo / DuckDB). See PHASE2.md.
- Voo is slower than DuckDB 2.0.1 on all five benchmark queries: 1.2x-2.6x at 1 thread and 2.5x-4.1x at 4 and 8 threads, with identical outputs. No general speed advantage is established and "100x" is not supported by any measurement.
- No `LICENSE` file yet; the license is the owner's decision.
- No macOS or Windows Python wheel (needs a machine to build on).

### Earlier work on this branch (before this file existed; commit-level history is in `git log`)
- Pipe-first language front end (`voo check [--json] [--fix]`, `voo plan`, `voo run`) with typed diagnostics, vectorised expression evaluation, null handling, string functions, quoted CSV fields (including newlines), radix sort, top-k for `sort |> limit`, a parallel CSV loader, projection pushdown.
- Optional Parquet input (`parquet`, `parquet-zstd`, `parquet-codecs` features), opt-in `VOO_LAZY_VALIDATE` and `VOO_PQ_SKIP`.
- Arrow C stream export and PyCapsule, Python wheel (host and manylinux_2_28), Wasm command build and a WIT component.
