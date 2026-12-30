# 13. Lightweight footprint

Date: 2026-12-30. Method note: WebSearch/WebFetch were not available in this session, so pages were fetched with curl and local measurements were taken on one Linux x86_64 machine (rustc 1.94.1, 24 logical CPUs, not the 2-CPU Colab).

## 1. Key findings

- Binary size is mostly a runtime-and-library decision. A default Rust hello-world was 3.95 MB; with size flags it was 294 KB. The min-sized-rust guide gets to ~8 KB only by dropping `libstd` and `core::fmt`.
- String formatting and panic machinery are the largest hidden cost in tiny binaries. The guide says `core::fmt` must be removed to get under 20 KB.
- Rust's embedded model is `core` always, `alloc` opt-in (needs an allocator), `std` only with an OS (Embedded Rust Book).
- Small runtimes already exist: WAMR core is tens of KB, MicroQuickJS needs ~100 KB ROM and 10 KB RAM, and Wasmtime can be shrunk to ~2 MB without its compiler.
- Mainstream data-engine downloads are 12-25 MB compressed; JS runtimes are 43-80 MB compressed.
- Startup: a static native binary is at the process-spawn floor (~1 ms). The Wasmtime CLI costs ~13 ms, CPython ~25 ms, `import numpy` ~166 ms.

## 2. Numbers

Local measurements (2026-12-30; mean of 100-300 spawns via Python subprocess, including spawn overhead; single machine):

| Item | Result |
|---|---|
| Rust hello, `rustc -O` | 3,954,248 B, 1.76 ms |
| Rust hello, opt-level=z, fat LTO, panic=abort, strip | 293,784 B, 1.72 ms |
| Same + `+crt-static` (glibc static) | 1,164,136 B, 1.09 ms |
| Same, wasm32-wasip1 | 40,738 B |
| Wasmtime 47.0.4 precompiled `.cwasm` of that wasm | 119,712 B |
| `/bin/true` (spawn floor) | 1.36 ms (1.10 ms in an earlier run) |
| `wasmtime run` .wasm / .cwasm | 13.48 ms / 12.48 ms |
| `python3 -c pass` / `import numpy` (numpy 2.5.0) | 25.22 ms / 165.60 ms |

The musl build failed (target not installed), so musl size is UNVERIFIED. pandas, polars and duckdb were not installed locally, so their import times are UNVERIFIED. Wasmtime 47.0.4 is older than the latest release (52.0.1).

Published figures:

| Item | Value | Source, date |
|---|---|---|
| Rust hello (macOS): build-std `optimize_for_size` / + `immediate-abort` / `no_main`; `no_std` | 51 KB / 30 KB / 8 KB; ~8 KB | min-sized-rust README, undated |
| WAMR core (cortex-m4f) | ~58.9K fast interp, ~56.3K classic interp, ~29.4K AOT runtime, ~21.4K libc-wasi | WAMR README, undated |
| WAMR CoreMark peak memory | 365 KB classic, 485 KB fast, 514 KB wasm3 | WAMR wiki, 2020-09-01 (stale) |
| WAMR vs native size, coremark -Os | native 23,120 B, wasm 10,457 B, AOT 17,348 B | WAMR wiki, 2020-09-01 (stale) |
| MicroQuickJS | 10 kB RAM, ~100 kB ROM (Thumb-2 incl. libc) | mquickjs README, undated |
| Wasmtime C API lib: release / no-default-features / + opt-level s | 19 MB / 2.1 MB / 2.4 MB | Wasmtime docs, numbers updated 2024-12-12 (stale) |
| Wasefire (Wasmtime + Pulley) | 256k RAM, ~300k flash | Wasmtime docs, same page |

Compressed Linux x86_64 release artifacts (not installed size; uncompressed UNVERIFIED), via GitHub and PyPI APIs:

| Artifact | Bytes | Published |
|---|---|---|
| DuckDB 2.0.1 CLI tar.gz (glibc / musl) | 24,797,496 / 23,279,074 | 2026-11-20 |
| duckdb 2.0.1 PyPI wheel (cp312) | 24,944,619 | 2026-11-20 |
| pandas 3.1.2 wheel (cp312) | 12,029,019 | 2026-11-30 |
| numpy 2.6.0 wheel (cp312) | 16,399,483 | 2026-12-28 |
| uv 0.14.0 tar.gz | 17,300,110 | 2026-12-17 |
| Wasmtime 52.0.1 tar.xz | 11,911,452 | 2026-12-22 |
| Deno 2.9.10 zip | 43,006,120 | 2026-12-22 |
| Bun 1.5.0 zip | 79,855,488 | 2026-12-18 |

polars 2.2.0 is the current PyPI version, but my filter returned no wheel size, so it is UNVERIFIED.

## 3. Implications for Voo

- Make the runtime freestanding-first: a core layer needing no libc and no allocator, with allocation as an opt-in library.
- Keep formatting, panic text and diagnostics out of the shipped artifact. Structured diagnostics for agents belong in the compiler, not the runtime.
- Allow caller-supplied memory regions, as MicroQuickJS does, so data kernels run with a fixed budget.
- Ship AOT output only. Never embed a compiler or JIT in the default binary (Wasmtime shrinks ~9x once its compiler is removed).
- Treat the Wasmtime CLI as unsuitable for startup-critical use. Precompiling saved only ~1 ms of ~13 ms here, so engine initialisation appears to dominate (inference, not tested).
- Proposed budget (not measured): hello-world under 100 KB static; engine core in low single-digit MB.
- Add a CI size-regression check from day one.

## 4. Recommendation

Make a freestanding native static binary the primary target, with a Wasm AOT target second, and a runtime core built on `core`-style primitives only. Main tradeoff: Voo's runtime cannot reuse Rust `std`, so it must supply its own formatting, I/O and allocation layers, which is more work and more `unsafe` than using `std`. Footprint alone says nothing about speed.

## 5. Open questions

- What are uncompressed install sizes and RSS at startup for DuckDB, polars, pandas and numpy?
- How much of the 8 KB result survives once real data kernels are linked in?
- Are `panic=immediate-abort` and `build-std` stable enough for Voo's own toolchain?
- Do the stale WAMR (2020) and Wasmtime (2024) figures still hold on current releases?
- What does Wasmtime's Pulley interpreter cost on a real MCU today?

## 6. Sources

- https://raw.githubusercontent.com/johnthagen/min-sized-rust/master/README.md
- https://raw.githubusercontent.com/bytecodealliance/wasm-micro-runtime/main/README.md
- https://raw.githubusercontent.com/wiki/bytecodealliance/wasm-micro-runtime/Performance.md
- https://github.com/bellard/mquickjs/raw/HEAD/README.md
- https://docs.wasmtime.dev/examples-minimal.html
- https://docs.rust-embedded.org/book/intro/no-std.html
- https://api.github.com/repos/duckdb/duckdb/releases/latest
- https://api.github.com/repos/bytecodealliance/wasmtime/releases/latest
- https://api.github.com/repos/oven-sh/bun/releases/latest
- https://api.github.com/repos/denoland/deno/releases/latest
- https://api.github.com/repos/astral-sh/uv/releases/latest
- https://pypi.org/pypi/polars/json
- https://pypi.org/pypi/duckdb/json
- https://pypi.org/pypi/pandas/json
- https://pypi.org/pypi/numpy/json
