# 06 - SIMD and portable vectorization

Research date: 2026-12-30. WebSearch failed with gateway errors for the whole session, so every fact below comes from fetched primary pages (see Sources). No independent third-party benchmarks were obtained.

## 1. Key findings

- **Rust `std::simd` is still nightly-only.** Tracking issue #86656 is open and the std docs call it a "nightly-only experimental API". The blocker list (portable-simd#364, opened 2023-09-10) covers lane-count bounds, mask element type and swizzles. The latest comment (2026-08-04) says two structural PRs (#493, #483) must land first.
- **The stable path works today.** AVX-512 target features and intrinsics stabilized in Rust 1.89.0 (2025-08-07); safe `#[target_feature]` functions in 1.86.0 (2025-04-03); `inline(always)` with `target_feature` in 1.101.0 (2026-12-24). I found no SVE entry in RELEASES.md.
- **Runtime dispatch is the established pattern.** Highway 1.4.0 supports 27 targets (x86 up to AVX3_SPR, NEON, SVE/SVE2, RVV 1.0, WASM, Power) with static or dynamic dispatch from one source. simdjson builds icelake, haswell, westmere and fallback kernels on x86, but only one on 64-bit ARM, where dispatch is unnecessary. It warns that passing `-mavx2` can break runtime dispatch.
- **Wider is not automatically faster.** simdjson disables LASX (256-bit) dispatch because its LASX kernel was about 5% slower overall, 14% in stage 1, than LSX (128-bit) on a Loongson 3A6000. The cause is moving bitmasks to scalar registers.
- **Autovectorization has documented limits (LLVM).** Floating-point reductions need `-fassociative-math -fno-signed-zeros -fno-trapping-math` on most targets. Possible aliasing is handled with runtime overlap checks and a scalar fallback. Gather/scatter is used only when the cost model approves. Complicated control flow and unvectorizable calls are skipped.
- **WASM:** fixed-width SIMD and relaxed SIMD are both phase 5; flexible (scalable) vectors are phase 1.
- **Hardware:** per Wikipedia, Alder Lake had AVX-512 fused off in early 2022, Zen 4 (2022) and Zen 5 (2024) support it, and AVX10 spec revision 3.0 made 512-bit mandatory (Phoronix, 2025-03-19). SVE runs at 512-bit on Fujitsu A64FX; GCC 8 added SVE autovectorization.

## 2. Numbers

| Item | Value | Source / date |
|---|---|---|
| WASM fixed-width SIMD, first version | Chrome 91, Firefox 89, Safari 16.4, Node 16.4, Wasmtime 0.33, Wasmer 2.0; Wasm3 none | WebAssembly features.json, fetched 2026-12-30 |
| WASM relaxed SIMD, first version | Chrome 114, Firefox 145, Safari 27.3, Node 21.0, Wasmtime 15, Wasmer 7.1; wazero none | same |
| simdjson claims | minify up to 20 GB/s; UTF-8 validation 14-45 GB/s; NDJSON 6 GB/s | simdjson README, fetched 2026-12-30; vendor claim, hardware UNVERIFIED |
| simdjson vs Serde, twitter.json into native structs | 5.52 vs 1.90 GB/s (re-verified 2026-12-31) | README chart text, same date; vendor claim, hardware UNVERIFIED |
| LASX vs LSX kernel | about 5% slower overall, 14% in stage 1 | simdjson implementation-selection doc, undated |
| Releases | Highway 1.4.0 (2026-04-23); simdjson v5.6.0 (2026-12-26) | GitHub release APIs |
| Lane ceiling at 512-bit | 16 lanes of 32-bit (512/32, arithmetic not a benchmark) | derived |
| Skylake-era AVX-512 clock levels | about 100/85/60% of turbo | Wikipedia, which tags it "dubious"; UNVERIFIED |
| Zen 4 AVX-512 datapath width | UNVERIFIED (not found) | - |
| AVX2 vs AVX-512 speedup for sort/aggregation | UNVERIFIED (none fetched) | - |
| Colab CPU instruction set | UNVERIFIED | - |

## 3. Implications for Voo

1. **Do not wait for `std::simd`.** Build runtime kernels on stable `core::arch`, `#[target_feature]` and runtime detection. The installed rustc 1.94.1 predates 1.101.0, so update the toolchain.
2. **Own a small vector abstraction** with a 128-bit baseline (NEON, WASM simd128, SSE) plus wider tiers, and make masks first-class (AVX-512/SVE predication).
3. **Define floating-point reduction order** (for example a fixed lane-tree) so results are identical across tiers. Offer a separate opt-in fast mode, since LLVM refuses to reorder by default.
4. **Dispatch by target:** x86 gets AVX2 plus one AVX-512 tier chosen at startup; arm64 NEON static; WASM simd128 static. Keep relaxed SIMD and SVE behind flags until their semantics are verified.
5. **Treat autovectorization as a bonus for glue code.** Hot sort, scan and aggregate kernels are written explicitly.
6. **Keep SIMD gains realistic.** The lane ceiling is 16 for 32-bit data, so a 100x stretch goal cannot come from SIMD alone.

## 4. Recommendation

Adopt the Highway model: write each kernel once against a Voo-owned vector abstraction, compile it per tier, dispatch at runtime on x86 and fix the tier at build time on arm64 and WASM. Ship a tier only if it wins on measured hardware. **Main tradeoff:** a common abstraction and multi-tier builds cost binary size and compile time, and can hide ISA-specific wins (for example AVX-512 compress or SVE predicates), which then need escape hatches.

## 5. Open questions

- What ISA flags does the Colab CPU expose (`lscpu`), and does it have AVX-512?
- What are real AVX2 vs AVX-512 results for sort and aggregation on current Intel and AMD parts, including clock behavior?
- Is Safari 27.3 relaxed SIMD shipped or preview, and are results deterministic across engines?
- How should a variable-length vector model (SVE, RVV) fit Voo's IR?
- Should Voo revisit `std::simd` after PRs #493 and #483 land?

## 6. Sources

- https://github.com/rust-lang/rust/issues/86656
- https://github.com/rust-lang/portable-simd/issues/364
- https://doc.rust-lang.org/std/simd/index.html
- https://raw.githubusercontent.com/rust-lang/rust/master/RELEASES.md
- https://raw.githubusercontent.com/rust-lang/stdarch/master/README.md (no SVE match)
- https://webassembly.org/features/ (table did not render)
- https://raw.githubusercontent.com/WebAssembly/website/main/features.json
- https://raw.githubusercontent.com/google/highway/master/README.md
- https://api.github.com/repos/google/highway/releases/latest
- https://raw.githubusercontent.com/simdjson/simdjson/master/README.md
- https://raw.githubusercontent.com/simdjson/simdjson/master/doc/implementation-selection.md
- https://api.github.com/repos/simdjson/simdjson/releases/latest
- https://llvm.org/docs/Vectorizers.html
- https://en.wikipedia.org/w/index.php?title=AVX-512&action=raw
- https://en.wikipedia.org/w/index.php?title=Advanced_Vector_Extensions&action=raw
- https://en.wikipedia.org/w/index.php?title=AArch64&action=raw
