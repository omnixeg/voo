# 22. Prior art in new languages

Data fetched 2026-12-31. Anything I could not confirm from a fetched page is marked UNVERIFIED.

## 1. Key findings

- **Mojo** reached 1.0.0 on 2026-08-11 and 1.3.0 on 2026-12-17. The compiler is open source (Apache-2.0 with LLVM exceptions). The roadmap now says Mojo "may or may not evolve into a full superset of Python", and untyped Python-style code is a stated non-goal for now. Phase 2 (systems application programming) is in progress; phase 3 (dynamic OOP) has not started.
- **Roc** shipped its first numbered release, 0.1.0, on 2026-11-30, eight years after design began. An architectural problem forced a scratch rewrite of the compiler in 2025, finished earlier in 2026. Its FFI answer is a platform/application split. The compiler is written in Zig and will never be self-hosted (FAQ).
- **Zig** is still pre-1.0: 0.16.0 (2026-04-13), 0.17.0 (2026-10-01), 0.17.1 (2026-11-02); master was 0.18.0-dev on 2026-12-30.
- **Gleam** targets existing runtimes (BEAM and JavaScript) and releases often: v1.15 to v1.20 between 2026-03-16 and 2026-12-30. v1.20.0 adds semver verification to `gleam publish`, because packages ignoring semver made upgrades error-prone.
- **Julia**: stable 1.13.6 (2026-12-28), with a separate LTS line (1.10.14).
- **Futhark** 1.0 (tagged 1.0.1) came on 2026-12-24, almost ten years after 0.1.0. The author's gate was not speed: every well-typed program had to be compilable to GPU code (nonuniform nested parallelism). The WebGPU backend still has many restrictions.
- **Halide** is not standalone: it is embedded in C++ and Python and targets x86, ARM, WebAssembly, RISC-V, CUDA, Metal, Vulkan and others (v22.1.0, 2026-10-31).
- **Bend 2 / HVM**: the Bend README claims C-like single-core speed and more on many cores, but shows only animated charts. Its own limitations list: strings are linked lists ("text processing is slow"), one GPU per program, and the compiler is "99% AI-written and not yet fully audited". Bend 1 programs do not carry over.
- **Carbon**: the roadmap calls end-2026 the "soonest" that 0.1 could ship and "very ambitious". Adding a memory-safety design pushed 0.1 out by at least a year.

## 2. Numbers

| Item | Value | Source, date |
|---|---|---|
| GitHub stars | Julia 49,349; Zig 43,373; Carbon 34,009; modular/modular (Mojo and MAX monorepo) 30,341; Bend 26,550; Gleam 22,165; HVM 11,381; Halide 6,675; Roc 6,397; Futhark 2,846 | GitHub API, 2026-12-31 |
| Stack Overflow 2025 usage table | Zig 2.1%, Gleam 1.1%, Mojo 0.4% (respondent subgroup UNVERIFIED; Julia, Roc, Futhark, Halide, Bend not captured, UNVERIFIED) | survey.stackoverflow.co/2025, 2026-12-31 |
| Roc vs C libdeflate | Median slowdown 2.6% (M1 MacBook Pro), 8.9% (Ryzen 3900X), 144 compression benchmarks; author-run, one project | Roc 0.1.0 post, 2026-11-30 |
| Mojo cadence | 1.0.0b1 2026-05-07, 1.0.0 08-11, 1.1.0 09-17, 1.2.0 10-22, 1.3.0 12-17 | Mojo releases page |
| Bend speed vs C or CUDA | UNVERIFIED (no figures in README text) | Bend README |
| Roc "builds faster than Go" | UNVERIFIED (claim only) | Roc 0.1.0 post |
| Mojo, Julia, Futhark, Halide speedups | UNVERIFIED (not fetched) | n/a |

Stars are a weak adoption proxy. Carbon and HVM have no GitHub "latest release" (404).

## 3. Implications for Voo

1. **Narrow scope.** Futhark needed about ten years to define a 1.0 gate, and Mojo walked back the Python-superset goal. Voo v0 should be array and table kernels (sort, group, aggregate, correlate), not a general-purpose language.
2. **Embed first.** Halide lives inside C++ and Python; Mojo exports to Python. Ship Python and Rust bindings plus a WASM module before any standalone ecosystem.
3. **Reuse runtimes.** Gleam rides BEAM and JS; Roc emits binaries and Wasm. Do not build a new VM.
4. **Strings are core.** Bend's linked-list strings are a cautionary tale for data processing. Pick a byte-slice or columnar string layout up front (see 02-columnar-formats).
5. **Compatibility tooling from day one.** Gleam's semver check and Futhark's "will remain working" goal argue for a stability policy and an API-diff check in the toolchain.
6. **Benchmarks are deliverables.** Bend asserts, Roc publishes method (medians of 15 runs, two machines). Every Voo "Nx faster" claim should name workload, baseline, hardware and harness; the 100x stretch is per workload.
7. **Freeze semantics before codegen.** Roc's 2025 scratch rewrite shows the cost of late type or memory-model changes. Specify the type, effect and memory model first.
8. **AI-written compilers need oracles.** Bend admits an unaudited AI-written compiler; if Voo uses AI-generated code, require differential tests against reference implementations.

## 4. Recommendation

Launch Voo as a narrow, embeddable data-parallel kernel language (Futhark and Halide lineage) that compiles to WASM and native and is called from Python and Rust, rather than a general-purpose language or a Python superset. **Main tradeoff:** a smaller initial audience and no standalone application ecosystem, plus a host-language boundary cost, in exchange for a credible, measurable performance claim and a feasible 1.0 gate.

## 5. Open questions

- Does Roc's near-C result generalize beyond one author-measured compression project, for example to sort and aggregate?
- What are Bend's real numbers against C? This needs a GPU; the Colab runtime is CPU-only.
- Which Mojo performance claims and 1.x compatibility guarantees hold? Not fetched.
- What is Voo's equivalent of Futhark's 1.0 gate?
- Zig: the GitHub "latest release" shows 0.15.1 while the download index lists 0.17.1; I used the index, reason for the gap UNVERIFIED.

## 6. Sources

- https://api.github.com/repos/modular/modular
- https://api.github.com/repos/roc-lang/roc
- https://api.github.com/repos/ziglang/zig
- https://api.github.com/repos/gleam-lang/gleam
- https://api.github.com/repos/JuliaLang/julia
- https://api.github.com/repos/diku-dk/futhark
- https://api.github.com/repos/halide/Halide
- https://api.github.com/repos/HigherOrderCO/Bend
- https://api.github.com/repos/HigherOrderCO/HVM
- https://api.github.com/repos/carbon-language/carbon-lang
- https://ziglang.org/download/index.json
- https://raw.githubusercontent.com/HigherOrderCO/Bend/main/README.md
- https://raw.githubusercontent.com/carbon-language/carbon-lang/trunk/docs/project/roadmap.md
- https://docs.modular.com/mojo/roadmap
- https://docs.modular.com/mojo/changelog
- https://rtfeldman.com/roc-0.1.0
- https://www.roc-lang.org/faq
- https://futhark-lang.org/blog/2026-12-24-futhark-1.0-released.html
- https://raw.githubusercontent.com/halide/Halide/main/README.md
- https://julialang.org/downloads/
- https://gleam.run/news/
- https://gleam.run/news/banning-zerover-and-verifying-semver
- https://survey.stackoverflow.co/2025/technology
