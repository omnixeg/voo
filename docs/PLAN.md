# Voo Plan to v0.1

Built only from `BRIEF.md` and research files 01-24, cited as (NN). "Gate" marks a planning threshold I set, not a finding. UNVERIFIED markings carry over.

## 1. Goals and non-goals

**Goals**
- At least parity with the best of DuckDB 2.x and Polars 2.x on a ClickBench subset and PDS-style queries, on one machine (01).
- Treat "100x" as a hypothesis to test per workload. The evidence so far: the best engines sit within 1.2x to 2x of each other (01), and no source supports 100x from sorting (03), SIMD alone (06), backends (08) or optimisation alone (18). Claim 10x or more only against pandas or on narrow fused workloads (01).
- Small footprint. The proposed hello-world budget is under 100 KB static (13; proposed, not measured).
- One portable artifact for desktop, server, browser and edge, plus a native tier for embedded and peak speed (08, 09, 13).
- Zero-copy Arrow interop and agent-first diagnostics (10, 14).

**Non-goals for v0.1**
- A general SQL engine (01) or a new file format (02).
- An own native backend, or a JIT in the default binary (08, 13).
- A cluster runtime (21) or streaming/incremental semantics (17).
- GPU beyond a spike (07), inference kernels (15), or post-quantum crypto in core (16).
- A general-purpose or Python-superset language (22), or APL-style glyph syntax (11).

## 2. Architecture decisions

- **Memory layout:** Arrow v1.5-compatible columns (validity bitmap, 64-byte aligned, string views) are canonical (02, 23). Each pipeline owns a region of fixed-size pages (about 256 KiB, tunable) under one budgeted, spillable buffer manager, with no GC (12).
- **Execution model:** a lazy typed plan IR with a rule-based optimizer (pushdowns, simplification, common-subplan elimination), then fused, push-based, chunked execution (18, 01). Kernels are morsel-driven two-phase hash aggregation (04), a pdqsort-family sort with SIMD for primitive keys (03), and one mergeable co-moment accumulator for var/cov/corr (05).
- **Compiler backend:** a Rust compiler lowers a typed SSA Voo IR to Wasm first. There is no own native backend, and LLVM AOT is an optional later tier (08). Hot paths stay visible to the optimizer (08).
- **WASM/native targets:** a pinned WASI 0.3.1 component described in WIT is the canonical artifact (09). A freestanding static native binary is a tier built from the same IR (13). Wasm kernels are single-threaded and ship scalar and SIMD128 variants (09, 06).
- **Interop/FFI:** a versioned C ABI, with the Arrow C Data/Stream structs implemented natively as the only data type crossing it. Python gets `__arrow_c_stream__`; WIT, N-API and ADBC are derived later (10). Parquet is read and written, and Vortex is only evaluated (02).
- **Agent-facing diagnostics:** `voo check --json` emits rustc-style stable codes, spans, nested notes and fixes with an applicability level, reporting all errors in one pass. A published context-free grammar, one canonical formatter, and MCP as a thin adapter complete it (14, 20).

## 3. Conflicts and resolutions

| # | Tension | Resolution |
|---|---|---|
| 1 | 08 says Wasm is the first and only target, 09 makes the Wasm component canonical, 13 makes native static primary | The Wasm component is canonical and native is a tier from the same IR. The Wasm-vs-native gap is UNVERIFIED (08, 09), so Phase 0 measures it. Owner decision 2 can reverse this. |
| 2 | 04 needs threads for morsels, while 09 says not to rely on Wasm threads | Native uses a morsel scheduler with a NUMA-agnostic interface. Wasm shards data across instances in the host. |
| 3 | 02 wants contiguous Arrow buffers, while 12 wants non-contiguous pages for spill | Each page holds one Arrow-layout chunk, and chunk streams cross the boundary (my inference). Page-iteration cost is unmeasured (12), so it is risk 3. |
| 4 | 05, 23 and 06 want stable, strict, fixed-order float math, at an unknown speed cost | Strict is the default and fast mode is opt-in. Phase 0 measures the penalty. |
| 5 | 18 fuses in the compiler, 08 prefers precompiled kernels, 13 forbids an embedded compiler | Precompile sort/aggregate/correlation kernels and fuse ahead of time. Vectorized and compiled engines perform close (04, 08), so fusion is an experiment. |
| 6 | 03 wants per-ISA SIMD sorts, while 06 says `std::simd` is nightly-only | Build a thin Voo-owned vector layer on stable `core::arch` (`wide` or `pulp` may back it) with a scalar fallback. Ship a tier only if it wins on measured hardware (06). |
| 7 | 13 wants a tiny runtime, while comparable single-binary tools are 10-17 MB (20) | One optional-component `voo` toolchain binary, with the runtime artifact separate under a CI size check. |
| 8 | 09 and 10 disagree on whether WASI 0.3.2/0.3.3 shipped, and on threads | Pin 0.3.1, which both confirm shipped (2026-08-11). |
| 9 | BRIEF lists rustc 1.94.1 and wasmtime 47, but 06 and 12 cite Rust 1.101.0 and 09 and 10 cite wasmtime 52.x | Upgrade in Phase 0 before any measurement. 13's startup numbers used wasmtime 47.0.4. |

## 4. Phased roadmap

| Phase | Scope | Exit criterion |
|---|---|---|
| 0 Spike | Upgrade toolchain. Build the harness on Colab, recording `lscpu` (06). Hand-written Rust sort, group-by and co-moment kernels, built native and wasm32-simd128. | A table with all 3 kernels on both targets, each against DuckDB 2.x and Polars 2.x on the same machine, repeated over 3 Colab sessions with variance. One script reproduces every number. |
| 1 Front end | Grammar (pipe-first ASCII), typed IR, lazy plan IR, `voo check --json`, published grammar file. | All 5 benchmark workloads parse. A seeded set of broken programs yields every error in one pass, with codes and applicability. Token counts for ASCII vs glyph syntax recorded (UNVERIFIED in 11, 14). |
| 2 Kernels | Sort, hash aggregation and co-moment kernels in the compiler. Arrow C Data/Stream export, Wasm component and native outputs. | Benchmark layer 1 outputs match reference results on every distribution. A Python consumer reads a Voo result through `__arrow_c_stream__` with a pointer-equality (zero-copy) check. |
| 3 Planner and memory | Pushdowns, fusion, `explain`, page manager, spill. | A query larger than the memory limit completes via spill with no cliff (12). `explain` shows the plan per operator. Layer 2 subset runs end to end. |
| 4 v0.1 | One `voo` binary (fmt, lsp, repl), maturin wheel, CI size check, published Voo-Bench. | All 5 workloads meet their thresholds or are published with honest ratios. The hello-world budget is checked in CI. Tag v0.1. |

## 5. Benchmark plan

Ratio means Voo time divided by the best of DuckDB 2.x and Polars 2.x on the same machine and session; 1.0 is parity. Follow ClickBench rules: three runs, hot is the best of runs 2 and 3, cold is reported separately, failures count as penalties, summary is a geometric mean (19). Verify output correctness before timing. Record versions, CPU, threads and data checksums. Colab RAM is UNVERIFIED (19), so sizes cap at 1e7-1e8 rows and SF1-SF10.

| # | Workload | Baseline | Metric | Success threshold (gate) |
|---|---|---|---|---|
| 1 | Sort of 1e7 and 1e8 u64/f32 keys on random, sorted, few-unique and skewed data (03) | ipnsort, vqsort via Highway FFI, DuckDB 2.x, Polars 2.x | Wall time per distribution and size, with no single headline | Ratio at most 1.0 vs ipnsort on every distribution. About 10x over LLVM `std::sort` on random primitives is the hypothesis (03, vendor claim). |
| 2 | Group-by `sum v1 by id1` (100 groups) and `sum v1, mean v3 by id3` (1,000,000 groups), 1e7 and 1e8 rows (04) | DuckDB 2.x, Polars 2.x | Hot wall time | Ratio at most 1.0 on both. The leaders are within about 1.5x at 1M groups (04), so a large win is not expected. |
| 3 | Pearson corr and var on f64 columns of 1e8 rows, including a shifted-mean case where naive variance goes negative (05) | DuckDB `corr`, Polars corr, two-pass reference | Wall time and max error vs the two-pass reference | No negative variance, and error no worse than the baselines. No speed claim until the penalty is measured (05). |
| 4 | ClickBench group-by/top-k subset, plus PDS-style TPC-H queries at SF1 and SF10 (named "PDS-style", not TPC-H, per 19) | DuckDB 2.x, Polars 2.x, pandas 3 for reference | Geomean ratio including load, cold and hot | Geomean ratio at most 1.0 (01). 10x applies only against pandas on narrow fused cases. |
| 5 | Hello-world and a sort+aggregate program: native static, .wasm and .cwasm | `wasmtime run` 13.48 ms, `python3 -c pass` 25.22 ms, Rust hello 293,784 B (all 13) | Bytes and mean spawn time | Hello-world under 100 KB static (13, proposed budget). Startup at most the Wasmtime CLI figure. musl size UNVERIFIED (13). |

## 6. Top 5 risks and cheapest retiring tests

1. **Wasm is far slower than native on kernels** (UNVERIFIED in 08, 09). Test: build one sort partition and one group-by as native and wasm32-simd128, and run them under wasmtime 52.x on Colab.
2. **No workload beats the best engines**, since layout, backend and SIMD give only constant factors (02, 06, 08). Test: one fused filter plus group-by kernel against lazy Polars 2.x on 1e8 rows.
3. **Page iteration, bitmap nulls and strict floats slow the kernels** (12, 23, 05; costs UNVERIFIED). Test: sum and corr over one contiguous buffer vs 256 KiB pages, and naive vs Welford updates, scalar and SIMD.
4. **The 2-CPU Colab cannot support credible ratios** (01, 19). Test: run the DuckDB and Polars baselines in 3 sessions and compare the spread to the margin being claimed.
5. **WASI 0.3 and the Component Model keep moving, and boundary cost is unknown** (09, 10). Test: a minimal 0.3.1 component taking a buffer, called from wasmtime 52 and jco, timing the boundary copy against an in-process call.

## 7. Decisions the owner must make

1. Retire "100x" as a promise and adopt "parity with the best of DuckDB 2.x and Polars 2.x" as the engineering target (01)?
2. After Phase 0 data, keep Wasm-first, or switch to native-first if the Wasm gap is large (08, 09 vs 13)?
3. Approve Apache-2.0 WITH LLVM-exception (24). The patent-grant fit is a legal question that was not verified.
4. Fund a GPU Colab runtime or a larger benchmark machine, or stay CPU-only for v0.1 (07, 19)?
5. Approve a narrow, embeddable, pipe-first ASCII kernel language over a general-purpose one (11, 22)?
6. Confirm deferral of streaming, distribution, post-quantum crypto and tiny-LLM support to after v0.1 (15, 16, 17, 21).
