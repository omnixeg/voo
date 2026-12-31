# 20. Tooling and ecosystem

Research date: 2026-12-31. All figures were fetched that day from the URLs in section 6. Release dates are the publish dates the registries reported.

## 1. Key findings (state of the art)

- **Single Rust binary tooling is the norm.** uv and Ruff ship as one native binary each. Their READMEs claim "10-100x faster" than pip and than Flake8/Black. This is a vendor claim: the benchmark pages hold charts, and I did not read the numbers behind them.
- **Tree-sitter is the default editor grammar.** It is an incremental parser with a pure-C11 runtime. It is meant to be error-robust and fast enough to run on every keystroke. It has official bindings for Rust, Python, Node, Wasm, Go and others.
- **LSP 3.18 is the current spec.** The spec site lists 3.19 as "upcoming".
- **Rust LSP libraries have diverged.** rust-analyzer's `lsp-server` is maintained. `tower-lsp` has had no release since 2023-08-11. Its fork `tower-lsp-server` is active.
- **Jupyter offers three kernel routes** (jupyter_client docs): wrap Python with ipykernel, implement the messaging protocol in the target language, or use the C++ xeus library. The Rust kernel evcxr takes the native route and ships a prebuilt binary plus `--install`.
- **dprint** runs formatter plugins as sandboxed Wasm, and its official list includes a Jupyter `.ipynb` plugin.
- **Distribution is tool-assisted.** maturin builds Python wheels, napi-rs builds Node packages, wasm-bindgen and jco serve browser and Node Wasm. `wasm-pack` has moved into the wasm-bindgen organisation.
- **Docs.** mdBook is at 0.5.4 (2026-07-06).

## 2. Numbers

| Item | Value | Source / date |
|---|---|---|
| tree-sitter crate | 0.27.3, 75.9M total downloads, 33.8M "recent" (window not verified) | crates.io, updated 2026-12-14 |
| web-tree-sitter wasm | 207.8 KB wasm + 151.8 KB JS (non-debug) | jsDelivr file list, v0.27.3 |
| rust-analyzer | 15.82 MB gz (x86_64 Linux) | GitHub release 2026-12-28 |
| uv | 17.3 MB tar.gz (x86_64 Linux), v0.14.0 | GitHub release 2026-12-17 |
| ruff | 10.29 MB tar.gz (x86_64 Linux), v0.17.8 | GitHub release 2026-12-17 |
| wasmtime | 11.91 MB tar.xz (x86_64 Linux), v52.0.1 | GitHub release 2026-12-22 |
| wasm-tools | 6.1 MB tar.gz (x86_64 Linux), v1.264.0 | GitHub release 2026-12-02 |
| evcxr_jupyter | 9.57 MB tar.gz (x86_64 Linux), v0.23.0 | GitHub release 2026-11-19 |
| lsp-server | 0.10.0, 21.5M downloads | crates.io, 2026-10-08 |
| tower-lsp / tower-lsp-server | 0.20.0 (2023-08-11) / 0.23.0 (2026-09-11) | crates.io |
| maturin | 1.17.3 | PyPI and GitHub, 2026-12-29 |
| jco | 1.44.0 | npm and GitHub, 2026-12-18 |
| uv / Ruff "10-100x faster" | UNVERIFIED (vendor README claim; chart data not read) | READMEs |
| Voo startup, parse, format or LSP latency | UNVERIFIED (nothing exists yet) | n/a |

## 3. Implications for Voo

- **One front-end, many consumers.** Build a lossless, error-tolerant concrete syntax tree (CST) in the compiler. The formatter, LSP, REPL and diagnostics should all read it. Then tools cannot drift from the compiler.
- **Ship one `voo` binary** with subcommands for `fmt`, `lsp`, `repl`, `pkg`, `doc` and the agent JSON diagnostic interface from 14-agent-native. Keep it a single static binary, as uv and Ruff do.
- **LSP on `lsp-server`**, synchronous and in-process, not `tower-lsp` (stale since 2023). Target spec 3.18.
- **Write a tree-sitter grammar early**, as soon as the Voo syntax exists. It gives editor highlighting and a browser playground through a roughly 360 KB web runtime. Keep a shared test corpus so it agrees with the compiler parser.
- **Formatter: one style, no options**, built into the binary. A dprint Wasm plugin can come later, for `.voo` and for embedded `.ipynb` cells.
- **REPL and Jupyter.** Make the REPL an incremental session on the same IR. Build the first kernel as an ipykernel wrapper over the Python wheel (the cheapest route). Move to a native kernel only if startup cost justifies it.
- **Distribution follows the interop decision in 10-interop-ffi.** Wheels via maturin, npm via napi-rs, Wasm via the component toolchain (wasm-bindgen / jco / wasm-tools), and a `cargo install` path for contributors.
- **Package manager.** Use a lockfile, content-addressed cache and a single resolver. The brief's data focus suggests packages should declare their Arrow schemas and kernels.

## 4. Recommendation

**Build the compiler front-end as a lossless, error-tolerant CST library, and ship everything (formatter, LSP, REPL, package manager, docs) as subcommands of one Rust binary. Publish it first as a maturin Python wheel plus a prebuilt native binary.** Add the tree-sitter grammar and the web runtime once the syntax freezes.

**Main tradeoff:** Voo then maintains two grammars, the compiler's parser and tree-sitter's, and they can drift. A shared corpus test mitigates this but does not remove it. A single binary is also larger (comparable tools are 10-17 MB, section 2), which works against "lightest" unless features are optional components.

## 5. Open questions

- What are uv's and Ruff's actual benchmark numbers, hardware and dates? Only vendor claims were retrieved.
- What do cold start, parse and format throughput cost for a Rust CST of this kind? Nothing is measured.
- Can the tree-sitter grammar be generated from the compiler grammar, or must it be hand-written?
- Does `cargo-component` (last crates.io update 2025-03-18) still matter, or have wasm-tools and wit-bindgen replaced it?
- What registry model suits data kernels: source packages, Wasm components or both? No evidence retrieved.

## 6. Sources (fetched 2026-12-31)

- https://api.github.com/repos/tree-sitter/tree-sitter/releases/latest
- https://api.github.com/repos/rust-lang/rust-analyzer/releases/latest
- https://api.github.com/repos/astral-sh/uv/releases/latest
- https://api.github.com/repos/astral-sh/ruff/releases/latest
- https://api.github.com/repos/dprint/dprint/releases/latest
- https://api.github.com/repos/evcxr/evcxr/releases/latest
- https://api.github.com/repos/bytecodealliance/jco/releases/latest
- https://api.github.com/repos/bytecodealliance/wasmtime/releases/latest
- https://api.github.com/repos/bytecodealliance/wasm-tools/releases/latest
- https://api.github.com/repos/bytecodealliance/wit-bindgen/releases/latest
- https://api.github.com/repos/PyO3/maturin/releases/latest
- https://api.github.com/repos/napi-rs/napi-rs/releases/latest
- https://api.github.com/repos/rust-lang/mdBook/releases/latest
- https://crates.io/api/v1/crates/tree-sitter
- https://crates.io/api/v1/crates/lsp-server
- https://crates.io/api/v1/crates/tower-lsp
- https://crates.io/api/v1/crates/tower-lsp-server
- https://crates.io/api/v1/crates/lsp-types
- https://crates.io/api/v1/crates/wasm-bindgen
- https://crates.io/api/v1/crates/wasm-pack
- https://crates.io/api/v1/crates/cargo-component
- https://registry.npmjs.org/tree-sitter/latest
- https://registry.npmjs.org/web-tree-sitter/latest
- https://registry.npmjs.org/@bytecodealliance/jco/latest
- https://registry.npmjs.org/@napi-rs/cli/latest
- https://pypi.org/pypi/maturin/json
- https://pypi.org/pypi/uv/json
- https://pypi.org/pypi/ipykernel/json
- https://pypi.org/pypi/jupyterlab/json
- https://data.jsdelivr.com/v1/package/npm/web-tree-sitter@0.27.3/flat
- https://raw.githubusercontent.com/astral-sh/uv/main/README.md and BENCHMARKS.md
- https://raw.githubusercontent.com/astral-sh/ruff/main/README.md
- https://raw.githubusercontent.com/tree-sitter/tree-sitter/master/README.md
- https://raw.githubusercontent.com/evcxr/evcxr/main/evcxr_jupyter/README.md
- https://raw.githubusercontent.com/drager/wasm-pack/master/README.md
- https://tree-sitter.github.io/tree-sitter/ and /creating-parsers/
- https://microsoft.github.io/language-server-protocol/specifications/lsp/3.18/specification/
- https://jupyter-client.readthedocs.io/en/stable/kernels.html
- https://dprint.dev/plugins/
