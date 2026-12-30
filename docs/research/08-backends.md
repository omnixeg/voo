# 08 Compiler backends

Retrieved 2026-12-30. Figures are as reported by sources; none reproduced by us.

## 1. Key findings

- **Three tiers exist.** LLVM: strongest optimizer, slowest compile. Cranelift: fast optimizing codegen in Rust, in production inside Wasmtime. Baselines (Winch, TPDE, copy-and-patch): lowest compile latency, weaker code.
- **Fast baselines are the recent advance.** TPDE (2025), under 8k lines of C++, compiles LLVM-IR 8-24x faster than LLVM -O0 with similar run time. Its Umbra back-end matches the hand-written DirectEmit (3.6k lines vs 11k).
- **Compile latency is the real cost of query compilation.** Compiled and vectorized engines perform similarly: compiled leads on calculation-heavy queries, vectorized on hash-join cache misses (Kersten et al.). Adaptive execution (interpret first, compile later) exists because LLVM takes hundreds of ms on complex queries.
- **QBE** is a tiny C backend with the full C ABI, but targets only amd64, arm64 and riscv64 and has no Wasm target. **MLIR** is infrastructure for building domain-specific IRs; we found no data-processing benchmarks for it.
- **Wasm is a mature target.** Wasm 3.0 was announced 2025-09-17 and includes GC, tail calls, exception handling and multiple memories. Binaryen's `wasm-opt` is the standard size/speed post-pass (Emscripten, wasm-pack, Kotlin, Dart).
- **Backend and IR design interact.** Perry moved from Cranelift to LLVM and first got up to 68x slower, because runtime-helper calls were opaque to LLVM's optimizer.

## 2. Numbers

| Item | Value | Source, date | Status |
|---|---|---|---|
| Latest LLVM release | 23.1.8 | GitHub API, published 2026-12-15 | Verified |
| Latest Wasmtime | v52.0.1 (installed here: 47) | GitHub API, published 2026-12-22 | Verified |
| Cranelift code speed | ~2% slower than V8, ~14% slower than WAVM (LLVM) | Cranelift README citing arXiv 2011.13127 (2020-11) | UNVERIFIED: README claim; the paper compares these engines but percentages not checked |
| Cranelift compile speed | ~10x faster than LLVM | same | UNVERIFIED |
| rustc debug build, Cranelift vs LLVM | 29.6 s vs 37.5 s wall; 125 vs 211 CPU-s | HN comment quoting a blog post, 2024-03-18 | UNVERIFIED (secondary) |
| TPDE vs LLVM -O0 (SPECint 2017, LLVM 19.1.3) | 8-24x faster compile; run time within ±9% | arXiv 2505.22610, 2025-05-28 | As reported |
| TPDE in Wasmtime | compile 4.27x faster than default Cranelift, 1.74x slower than Winch; run time 1.64x slower than default Cranelift, 1.14x faster than Winch; no vector ops | same | As reported |
| Copy-and-patch (TPC-H) | codegen up to 276x faster than LLVM -O0; code 14% faster than -O0, 24% slower than -O3 | arXiv 2011.13127, 2020-11-26 | As reported |
| LLVM latency in HyPer | 54 ms for a tiny catalog query; ~1 s for largest TPC-DS query | TUM adaptive-execution paper (date not captured) | As reported; date UNVERIFIED |
| Perry Cranelift to LLVM | +20-50 ms per file (8-19%); first cutover up to 68x slower on method calls | perryts.com, 2026-04-12, corrected 2026-09 | Vendor self-reported; one headline figure retracted by the author |
| libwasmtime.so size | 260M debug, 19M release, ~700K after size tuning on nightly | Wasmtime docs, figures dated 2024-12-12 | Stale |
| Typical small .wasm sizes | not found | search engine blocked us | UNVERIFIED |

## 3. Implications for Voo

1. **Backends give constant factors, not 100x.** LLVM vs Cranelift is ~14% (UNVERIFIED), and copy-and-patch code is within 24% of -O3. Only leaving interpretation yields ~10x. The 100x stretch must come from algorithms, memory layout and vector kernels.
2. **Do not write a native backend.** Define a small typed SSA Voo IR and lower it to Wasm first.
3. **Keep hot-path primitives visible to the optimizer.** Do not hide value-representation or allocation operations behind opaque runtime calls (Perry lesson).
4. **Ship precompiled vectorized kernels** for sort, aggregate and correlation; use runtime codegen only for fused expressions. Kersten et al. note precompiled primitives avoid compile time.
5. **Use tiers for runtime-generated code:** Winch (baseline) first, Cranelift for hot code. Use Wasmtime's compilation cache and pre-compiled modules.
6. **Control binary size** by avoiding panic and allocator machinery, running `wasm-opt`, and measuring `-Os` vs `-Oz`.
7. **Keep LLVM as a later optional AOT path** for peak native speed; QBE cannot serve the browser.
8. **Defer MLIR** until there is a concrete need for multi-level tensor or loop IRs.

## 4. Recommendation

Make **WebAssembly the first and only shipped target**, executed by Wasmtime (Winch plus Cranelift) on server, edge and desktop and by the browser engine on the web. Design the Voo IR so an LLVM AOT backend can be added later.

**Main tradeoff:** a lower peak-speed ceiling than native LLVM. Cranelift's own claim is ~14%, but Wasm-specific costs (bounds checks, SIMD width) are unmeasured here. In exchange we get one artifact for every platform, fast compile, and no backend to maintain.

## 5. Open questions

- How much slower is Wasm than native for sort and aggregation kernels, including SIMD and threads? Benchmark on the Colab 2-CPU session.
- Does the ~14% Cranelift gap hold on data-processing kernels?
- Which embedded targets can run Wasm? Wasmtime lists "Portable Interpretation"; not read.
- Does runtime fusion beat precompiled vector kernels on Voo workloads?
- What is the real size of a minimal Voo program in Wasm?

## 6. Sources

Fetched (HTTP 200). Blocked or 404 URLs are not listed.

- https://api.github.com/repos/llvm/llvm-project/releases/latest
- https://api.github.com/repos/bytecodealliance/wasmtime/releases/latest
- https://c9x.me/compile/
- https://mlir.llvm.org/
- https://cranelift.dev/
- https://raw.githubusercontent.com/bytecodealliance/wasmtime/main/cranelift/README.md
- https://raw.githubusercontent.com/bytecodealliance/wasmtime/main/cranelift/docs/compare-llvm.md
- https://raw.githubusercontent.com/bytecodealliance/wasmtime/main/winch/README.md
- https://raw.githubusercontent.com/rust-lang/rustc_codegen_cranelift/main/Readme.md
- https://raw.githubusercontent.com/WebAssembly/binaryen/main/README.md
- https://news.ycombinator.com/item?id=39743447
- https://www.perryts.com/en/blog/cranelift-to-llvm
- https://arxiv.org/pdf/2505.22610
- https://arxiv.org/pdf/2011.13127
- https://www.vldb.org/pvldb/vol11/p2209-kersten.pdf
- https://www.vldb.org/pvldb/vol4/p539-neumann.pdf
- https://db.in.tum.de/~leis/papers/adaptiveexecution.pdf
- https://rustwasm.github.io/docs/book/reference/code-size.html
- https://docs.wasmtime.dev/examples-minimal.html
- https://docs.wasmtime.dev/examples-fast-compilation.html
- https://webassembly.org/news/2025-09-17-wasm-3.0/
