# 12. Memory model and runtime

Research date: 2026-12-30. Scope: no-GC designs, arenas/regions, ownership, tiny runtime, allocators, out-of-core spill.

## 1. Key findings

- Data engines avoid per-object allocation on hot paths. DuckDB streams small chunks through operators and never fully materialises its sources. Intermediates are spilled to a temp directory only when the memory limit is exceeded (DuckDB blog, 2024-07-09).
- Spilling works best on fixed-size pages. DuckDB's buffer manager handles both persistent and temporary data, and its sort uses 256 KiB pages plus an iterator over non-contiguous pages, so sorted runs spill page by page (2024-03-29, 2025-09-24).
- Arenas fit this workload. bumpalo describes bump allocation as suited to phase-oriented allocation: objects allocated together, used, and freed together. It cannot free single objects, and it is `no_std`.
- General-purpose allocators are still actively maintained: mimalloc v3.7.3 (2026-12-22) and jemalloc 5.4.0. mimalloc v3 has first-class heaps and WASI/Emscripten support.
- Tiny Wasm allocators are a maintenance risk: wee_alloc is archived.
- Wasm is moving toward Voo's needs. Memory64 and multiple memories are finished proposals (Wasm 3.0). Custom Page Sizes (1 byte or 64 KiB) is at phase 3.
- Polars' streaming engine handles larger-than-memory data but falls back to its in-memory engine for operators it does not stream. Partial out-of-core support creates performance and memory cliffs.

## 2. Numbers

| Item | Value | Source, date |
|---|---|---|
| DuckDB `memory_limit` default | 80% of RAM | DuckDB blog, 2024-07-09 |
| DuckDB `max_temp_directory_size` default | 90% of remaining disk | DuckDB blog, 2024-07-09 |
| DuckDB sort page size | 256 KiB default | DuckDB blog, 2025-09-24 |
| DuckDB new sort vs old (M1 Max, 64 GB, 30 GB limit) | ~2x at SF1/SF10, >3x at SF100; ~10x on presorted data; >2x on random 1000M rows | DuckDB blog, 2025-09-24 (vendor, one laptop) |
| mimalloc core size | ~12k LOC | mimalloc readme, v3.7.3, 2026-12-22 |
| mimalloc metadata overhead | ~0.2% | same |
| mimalloc secure-mode cost | ~10% on average | same (vendor claim) |
| mimalloc vs jemalloc/tcmalloc | "outperforms"; no figures fetched | UNVERIFIED |
| wee_alloc code size | under 1 KB, ~1.2 KB with size classes; 2 words overhead per allocation | wee_alloc README (author claim, not measured) |
| wee_alloc status | archived; last push 2023-02-28; last crates.io release 0.4.5, 2019-08-22 | GitHub and crates.io APIs |
| bumpalo | 3.20.4, updated 2026-11-13; ~892M downloads | crates.io API |
| jemalloc | 5.4.0 released 2026-09-17; repo not archived | GitHub API |
| Arena vs malloc speedup for Voo workloads | not measured | UNVERIFIED |
| Voo minimal runtime size in .wasm | not measured | UNVERIFIED |

## 3. Implications for Voo

1. **Region per pipeline.** Each query or pipeline owns a region. Column buffers live in it and are freed at once, so there is no GC and no per-object free.
2. **Fixed-size pages for column chunks.** Start near 256 KiB and make it tunable. Operators must accept non-contiguous page sequences from day one so spill is page-granular.
3. **One memory budget, one buffer manager.** Provide a memory limit and temp directory in the runtime. Every data operator (sort, group-by, join) must spill, rather than only some, to avoid the Polars-style cliff.
4. **Ownership.** Buffers have a single owner and are moved between stages. Region lifetimes are checked at compile time. Avoid exposing a full borrow checker to users (this design space was not researched here).
5. **Pluggable allocator.** Built-in bump arena plus page manager as the only allocator on Wasm and embedded targets. mimalloc is an optional native backend. Do not depend on wee_alloc.
6. **Wasm targets.** Use Memory64 where hosts support it. Consider multiple memories, and Custom Page Sizes for embedded once it ships.
7. **Toolchain.** Rust stable is 1.101.0 (2026-12-24), which stabilises `#[optimize]` for size or speed. The brief lists rustc 1.94.1. The std docs mark the `Allocator` trait as stable since 1.100.0, but I did not confirm that `Vec::new_in` is also stable. Verify before relying on it.

## 4. Recommendation

Adopt region-based memory with uniquely-owned buffers, fixed-size pages and a single budgeted buffer manager that spills to disk. No GC. The runtime is a bump arena plus a page manager, with mimalloc as an optional native backend.

**Main tradeoff:** regions restrict the lifetime of long-lived or shared structures (caches, graphs), forcing copies or explicit promotion to a longer-lived region. Page-based layout also adds indexing cost for non-contiguous data (DuckDB uses fastmod to reduce it), and in exchange spill becomes cheap and uniform.

## 5. Open questions

- What is the real cost of non-contiguous page iteration versus contiguous buffers in Voo kernels? Measure on the Colab session.
- What is the byte size of a minimal Voo runtime in .wasm?
- Which user-visible ownership model fits best? Rust, Zig, Vale, Hylo and Mojo were not surveyed.
- How do Wasm GC and the component model interact with a no-GC runtime? Not checked.
- How should spill work in the browser, where there is no temp directory? Not checked.
- Does Custom Page Sizes reach browsers and wasmtime in a usable form?
- How much does mimalloc gain over the system allocator on Voo workloads?

## 6. Sources

- https://duckdb.org/2024/07/09/memory-management.html
- https://duckdb.org/2024/03/29/external-aggregation.html
- https://duckdb.org/2025/09/24/sorting-again.html
- https://raw.githubusercontent.com/microsoft/mimalloc/dev3/readme.md
- https://api.github.com/repos/microsoft/mimalloc/releases/latest
- https://api.github.com/repos/jemalloc/jemalloc/releases/latest
- https://api.github.com/repos/jemalloc/jemalloc
- https://raw.githubusercontent.com/jemalloc/jemalloc/dev/README
- https://raw.githubusercontent.com/fitzgen/bumpalo/main/README.md
- https://crates.io/api/v1/crates/bumpalo
- https://raw.githubusercontent.com/rustwasm/wee_alloc/master/README.md
- https://api.github.com/repos/rustwasm/wee_alloc
- https://crates.io/api/v1/crates/wee_alloc
- https://raw.githubusercontent.com/WebAssembly/proposals/main/README.md
- https://raw.githubusercontent.com/WebAssembly/proposals/main/finished-proposals.md
- https://raw.githubusercontent.com/WebAssembly/custom-page-sizes/main/proposals/custom-page-sizes/Overview.md
- https://docs.pola.rs/user-guide/concepts/streaming/
- https://doc.rust-lang.org/std/alloc/trait.Allocator.html
- https://raw.githubusercontent.com/rust-lang/rust/master/RELEASES.md
