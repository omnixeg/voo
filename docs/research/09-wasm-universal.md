# 09. WASM and WASI as a universal target

Research date: 2026-12-30. **Coverage note:** WebSearch failed with gateway HTTP 500 errors, and WebFetch returned content for only two pages. Four more sources were read with curl. No benchmark, binary-size, startup-time or per-runtime support-matrix data was obtained, so all of those are marked UNVERIFIED.

## 1. Key findings

- WASI 0.3.0 shipped on 2026-06-11 and 0.3.1 on 2026-08-11. 0.3 adds native async to the Component Model: `async func`, `stream<T>` and `future<T>`. The 0.2 interfaces were reworked to use them, and `wasi:io` was removed.
- Wasmtime 46 and later enables WASI 0.3 by default, and jco supports it. Runtimes may keep 0.2 alongside 0.3 or polyfill 0.2 on top of it.
- Wasmtime is at v52.0.1 (2026-12-22). BRIEF.md lists wasmtime 47, so the local runtime is several major versions behind.
- The roadmap gives no WASI 1.0 date. It says 1.0 may be scheduled outside the two-month patch train.
- The Component Model repo states no standardization phase. A formal spec and a reference interpreter are listed as future additions.
- **Conflict:** the repo page lists 0.3.3 as newest and says it adds cooperative threads. The roadmap still shows 0.3.2 (2026-10-13) and 0.3.3 (2026-12-08) as "Planned" and lists threading built-ins as a possible future addition. This is unresolved.
- In core WebAssembly, the Threads and Wide Arithmetic proposals are Phase 4, and JS Promise Integration is Phase 5. Stack Switching and Custom Page Sizes are Phase 3.
- Fixed-width SIMD is broadly shipped in browsers: caniuse shows 96.75% global usage.

## 2. Numbers

| Item | Value | Source | Date | Status |
|---|---|---|---|---|
| WASI 0.3.0 release | 2026-06-11 | wasi.dev/roadmap | fetched 2026-12-30 | Verified |
| WASI 0.3.1 release | 2026-08-11 | wasi.dev/roadmap | fetched 2026-12-30 | Verified |
| Wasmtime default-on for 0.3 | v46+ | wasi.dev/roadmap | fetched 2026-12-30 | Verified |
| Wasmtime latest | v52.0.1, published 2026-12-22 | GitHub releases API | fetched 2026-12-30 | Verified |
| Browser SIMD global usage | 96.75% | caniuse data (Fyrd/caniuse, wasm-simd.json) | fetched 2026-12-30; snapshot date not shown | Verified, snapshot date unknown |
| First browser versions with SIMD | Chrome 91, Edge 91, Firefox 89, Safari 16.4, iOS Safari 16.4 | same | same | Verified |
| WASI 0.3.2 / 0.3.3 actually released | conflicting | roadmap vs repo | fetched 2026-12-30 | Conflicting |
| Cold start / instantiation time | none | none | none | UNVERIFIED |
| Binary size of a data kernel | none | none | none | UNVERIFIED |
| WASM vs native speed (sort, aggregate, correlate) | none | none | none | UNVERIFIED |
| SIMD / relaxed SIMD / threads per server runtime | none (webassembly.org table loads via JavaScript and was empty) | none | none | UNVERIFIED |
| Relaxed SIMD browser support | none | none | none | UNVERIFIED |

## 3. Implications for Voo

These are design inferences, not findings.

- **Use WIT as the interop contract.** Any language with component tooling can then call a Voo component without bespoke FFI, which serves the "interoperable with any language" goal.
- **Model pipelines on `stream<T>`.** Chunked columnar batches map naturally onto async streams.
- **Target WASI 0.3 first** and pin the exact patch version. Treat 0.2 as a compatibility layer only if a required host needs it.
- **Do not depend on WASM threads yet.** Core threads are still Phase 4 and component-level threads are contradictory across sources. Design kernels as single-threaded, chunked and SIMD-friendly, and get parallelism by sharding data across instances in the host.
- **Ship scalar and SIMD kernel variants** and select one at load time. Browser SIMD is near-universal, but runtime support is unverified.
- **Keep a native backend** compiled from the same IR. Nothing gathered shows WASM approaching the ~100x stretch goal, and the WASM-to-native gap is unmeasured.
- **Upgrade the local wasmtime** from 47 to 52.x before benchmarking, so results reflect the current runtime.
- **Gate with measurements** on the Colab session (2 CPUs) before promoting WASM beyond a portable tier.

## 4. Recommendation

Make a WASI 0.3 component, described in WIT, the canonical portable artifact and interop boundary for Voo. Treat native code as an optimization tier built from the same IR.

**Main tradeoff:** Voo ties itself to a specification that is still moving. Patch releases come every two months, there is no 1.0 date, and threads are unsettled. The performance gap versus native is also unmeasured. Mitigate by pinning a version and requiring a benchmark gate before WASM carries performance-critical workloads.

## 5. Open questions

- Were 0.3.2 and 0.3.3 released, and does 0.3.3 really include cooperative threads?
- Are component-level threads cooperative only, or can they run in parallel, and in which runtimes and browsers?
- What are cold-start and instantiation times for a component with a data kernel in wasmtime 52?
- What size is a minimal Voo component, and how much do the WIT and Canonical ABI glue add?
- How close does WASM get to native on sort, aggregation and correlation, with and without SIMD?
- Is relaxed SIMD consistent across runtimes and browsers?
- How does a 0.3 component run in a browser (jco path), and at what cost?
- Do memory limits constrain large datasets, and is memory64 usable in the target runtimes?

## 6. Sources

Fetched with content returned:

- https://wasi.dev/roadmap
- https://github.com/WebAssembly/component-model
- https://api.github.com/repos/bytecodealliance/wasmtime/releases?per_page=8
- https://raw.githubusercontent.com/WebAssembly/proposals/main/README.md
- https://raw.githubusercontent.com/Fyrd/caniuse/main/features-json/wasm-simd.json
- https://webassembly.org/features/ (page text only; the support table did not load, nothing taken from it)
- /home/osiris/voo-programming-language/docs/BRIEF.md (local)

Attempted with no usable content: webassembly.org/roadmap/, github.com/bytecodealliance/wasmtime/releases, caniuse.com/wasm-simd, bytecodealliance.org/articles, and two WebSearch queries.
