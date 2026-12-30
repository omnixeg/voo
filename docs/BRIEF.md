# Voo: project brief (research phase)

Voo is a new programming language. Goals set by the owner:
- Lightest and fastest language for data processing: sorting, arranging, correlations, aggregation, analysis.
- Modern and cross-platform (desktop, server, browser, edge, embedded).
- Interoperable with any programming language.
- First-class for AI agents (tool use, structured diagnostics, token-efficient, LLM-friendly syntax).
- Aware of post-quantum cryptography and tiny/on-device LLMs.
- Ambition: beat existing tools by a large factor (stretch goal ~100x on selected workloads).

Status: research phase only. No grammar and no compiler yet. Current compiler plan: Rust implementation, WASM and/or native backend.
Dev toolchain installed: rustc 1.94.1, wasm-tools, wasmtime 47, cargo-nextest, a Colab session for heavy benchmarks (2 CPUs, CPU runtime).
