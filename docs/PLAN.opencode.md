# PLAN.opencode.md

## 1. Goals and non-goals

**Goals** (from BRIEF.md §1–§9, carried forward with UNVERIFIED markings):
- Lightest and fastest language for data processing: sorting, arranging, correlations, aggregation, analysis.
- Modern and cross-platform (desktop, server, browser, edge, embedded).
- Interoperable with any programming language.
- First-class for AI agents (tool use, structured diagnostics, token-efficient, LLM-friendly syntax).
- Aware of post-quantum cryptography and tiny/on-device LLMs.
- Beat existing tools by a large factor on selected workloads: stretch goal ~100x, treated as a hypothesis per workload, not a promise.

**Non-goals** (realistic, per research):
- Do not claim 100x over DuckDB/Polars on comparable hardware (BRIEF.md §4 gives up the headline for credibility; §5 shows ratios may not transfer to 2-CPU; §19 says 100x only against pandas as reference).
- Do not rebuild a general SQL engine (BRIEF.md §3 implications: target fused specialised kernels for sort, top-k, groupby and correlation).
- Do not wait for `std::simd` (06: nightly-only, unstable).
- Do not depend on WASM threads yet (09: core threads Phase 4, contradictory across sources).
- Do not require a GPU (07: v1 CPU-only; 150x headline is against pandas only).
- Do not embed a compiler or JIT in the default binary (13: Wasmtime shrinks ~9x once compiler removed).
- Do not claim 100x LLM speedup (15: no evidence supports one).
- Do not publish "100x over DuckDB" until measured (BRIEF.md §4 recommendation).

## 2. Architecture decisions — one line each, citing the research file it comes from

1. **Memory layout**: Arrow-compatible columns with validity bitmap, fixed-width value buffers, StringView-style strings, 64-byte aligned and padded (02).
2. **Execution model**: Lazy plans by default with predicate and projection pushdown; fuse map/filter/aggregate into streaming kernels rather than interpreting operator trees (01, 18).
3. **Compiler backend**: Define a small typed SSA Voo IR and lower it to Wasm first via Cranelift/Wasmtime; do not write a native backend (08).
4. **WASM/native targets**: Wasm the sole shipped target; native LLVM backend deferred as optional AOT path for peak speed; IR designed so LLVM can be added later (09).
5. **Interop/FFI**: C ABI + Arrow C Data/Stream Interface as the canonical boundary; generate headers with cbindgen, emit PyCapsule for Python, WIT for component model, derive from one description (10).
6. **Agent-facing diagnostics**: rustc-style JSON diagnostic output carrying error codes, byte spans, nested notes, rendered message, and suggested_replacement with applicability level; primary agent interface, MCP as thin layer on top (14).

## 3. Conflicts or tensions between research reports, and how I resolve them

- **100x claim credibility vs evidence**: BRIEF.md §4 recommends giving up the 100x headline against best engines for credibility because evidence shows 1.2x–2x gaps between them. §5 says published ratios may not transfer to a 2-CPU Colab. §19 says 100x only against pandas, shown for reference. Resolution: target at least parity with DuckDB 2.x and Polars 2.x on a ClickBench subset and PDS-H, run on one machine; claim 10x+ only against pandas on narrow fused workloads.

- **WASM performance gap unmeasured**: 08 says ~14% Cranelift gap unverified for data-processing kernels; 09 says the WASM-to-native gap is unmeasured; 06 says the SIMD lane ceiling is 16 for 32-bit data, so 100x cannot come from SIMD alone. Resolution: make Wasm the shipped target but gate performance claims on Colab benchmarks; keep native LLVM as an optional later AOT path; do not promote Wasm beyond a portable tier without benchmark proof.

- **Determinism vs speed in float arithmetic**: 23 says strict determinism gives up the speed of fused and relaxed instructions; 06 says LLVM refuses to reorder by default and autovectorization has documented limits; 03 says VQSort vendor claims up to 20x over std::sort but on one Skylake-X Xeon. Resolution: make floats strict by default with explicit opt-in relaxed modes (`relaxed`, `algebraic`); benchmark the cost on Colab 2-CPU before promoting fast modes; carry the UNVERIFIED status of relaxed-SIMD engine support (23).

- **GPU inclusion timing**: 07 says ship v1 CPU-only and define device-agnostic operator interfaces; but 07 also says the 150x headline is against pandas only, not against DuckDB/Polars; 04 says GPU gains come from compressed-domain execution and the compiler. Resolution: v1 CPU-only with device-agnostic interfaces; add optional GPU backend via wgpu after a measured spike on a Colab GPU; keep placement inspectable with an `explain` that reports CPU, GPU or fallback per operator.

- **Runtime footprint vs optimization tradeoff**: 13 says freestanding-first runtime, hello under 100 KB; 08 says LLVM gives better peak speed than Cranelift; 04 says 100x must come from algorithms, memory layout and vector kernels, not the backend. Resolution: adopt region-based memory with bump arena + page manager (13), ship Wasm via Cranelift/Wasmtime (08), accept ~14% speed ceiling for cross-platform compatibility; carry the UNVERIFIED status of mimalloc gains over system allocator on Voo workloads (08).

## 4. Phased roadmap (phase 0 spike → v0.1), each phase with a measurable exit criterion

**Phase 0 – Spike** (4 weeks): Build prototype compiler front-end: CST parser, lossless AST, basic optimizer (predicate pushdown, constant folding), Voo IR, Cranelift backend producing Wasm. Measure on Colab 2-CPU: parse+format+explain latency, binary size, IR round-trip losslessness. Exit criterion: binary ≤5 MB, parse+format+explain ≤50 ms per expression, IR round-trips losslessly.

**Phase 1 – Core kernels** (8 weeks): Add sort (pdqsort-family core + SIMD partition base case), hash aggregation (two-phase with radix-partitioned merge, linear probing, tag bits, spillable fixed-size-row layout), correlation (Welford co-moment accumulator with pairwise merge). Add region-based memory (bump arena + page manager). Exit criterion: sort 1e7 32-bit ints ≤2× DuckDB time on Colab 2-CPU; aggregate 1e6 groups ≤2× DuckDB time; correlate 1e6 rows ≤2× Polars time.

**Phase 2 – Interop and diagnostics** (6 weeks): Add Arrow C Data/Stream FFI boundary (10), rustc-style JSON diagnostics (14), WIT component description for the component model. Add ClickBench subset runner. Exit criterion: Python interop round-trip (load Voo data from PyCapsule, execute, return) valid; diagnostics JSON valid per rustc schema; `voo check --json` runs on test programs.

**Phase 0.1 – v0.1 release** (4 weeks): Polish, documentation, size-regression CI. Exit criterion: Voo-Bench kernel suite runs on Colab 2-CPU with ratios reported vs DuckDB/Polars; binary size ≤10 MB (including runtime); all Phase 2 exit criteria met.

## 5. Benchmark plan: 5 concrete workloads, baseline tool for each, metric, success threshold

| # | Workload | Baseline tool | Metric | Success threshold |
|---|----------|--------------|--------|-------------------|
| 1 | Sort 32-bit integers, 1e7 rows | DuckDB 2.0.1 | Time (seconds) | ≤2× DuckDB time on same Colab 2-CPU hardware |
| 2 | Group-by aggregate with 1e6 distinct groups | DuckDB 2.0.1 | Time (seconds) | ≤2× DuckDB time |
| 3 | Pearson correlation, 1e6 rows | Polars 2.2.0 | Time (seconds) | ≤2× Polars time |
| 4 | ClickBench subset (10 queries) | DuckDB 2.0.1 / Polars 2.2.0 | Geometric mean ratio | ≤2× best engine (DuckDB or Polars) |
| 5 | PDS-H SF10 | Polars streaming | Time (seconds) | ≤2× Polars streaming time |

All benchmarks: report CPU model, thread count, OS, data checksums; disable result caches; report cold and hot separately; geometric mean of per-query ratios; only what fits a 2-CPU session (1e7–1e8 rows; 1e9 out of scope).

## 6. Top 5 risks and the cheapest test that would retire each

1. **WASM performance gap larger than expected**: Cheapest test – benchmark sort/aggregate kernels on Wasm (wasmtime 52) vs native on Colab 2-CPU; if gap >40%, re-evaluate Wasm-as-only-target.

2. **Arrow interop compatibility issues discovered late**: Cheapest test – early Python Capsule round-trip: load Arrow schema/array from Voo, execute in Pandas, verify output correctness; do this in Phase 1, not Phase 2.

3. **100x claim not achievable undermines credibility**: Cheapest test – measure Voo kernels against pandas 3.1.2 and DuckDB/Polars on identical Colab hardware; if Voo is <10× over pandas, adjust marketing claims to match evidence.

4. **SIMD portability across ISAs fails**: Cheapest test – measure sort/aggregate on Colab CPU, testing WASM SIMD128, AVX2, and if available AVX-512; document per-ISA results; if WASM SIMD significantly slower, fix vector abstraction tier selection.

5. **Runtime footprint exceeds embedded/edge targets**: Cheapest test – measure minimal Voo static binary size with `panic=abort`, `opt-level=z`, strip, no std; target ≤100 KB hello world (per 13-footprint findings); if larger, audit allocator and formatting inclusions.

## 7. Decisions the owner must make (max 6)

1. **100x claim posture**: Pursue "100x on selected workloads" as a per-workload hypothesis to test, or abandon the headline for credibility (BRIEF.md §4 tradeoff).

2. **GPU backend inclusion**: Ship v1 CPU-only with device-agnostic interfaces, or include wgpu GPU path from v0.1 after a measured spike (07 §4).

3. **Runtime memory model**: Region-based with bump arena + page manager (13), or include full GC for user convenience at footprint cost.

4. **LLVM as optional AOT path**: Defer native LLVM backend indefinitely, or include from v1 as optional target despite maintenance cost (08 §3).

5. **Post-quantum cryptography scope**: Include optional PQ module from v0.1 with ML-DSA-65/ML-KEM-768 (16), or defer to post-v0.1 once RustCrypto crates are audited.

6. **Licensing finalization**: Apache-2.0 WITH LLVM-exception (24 §4), or alternative permissive license; note the tradeoff of no copyleft protection.

DONE PLAN