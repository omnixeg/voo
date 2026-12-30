---
name: voo-compiler
description: Build the Voo programming language compiler in Rust in four gated stages (lexer/parser, typed AST + semantic analysis, code generation to WASM or an interpreter, autonomous test-fix loop). Use when implementing or extending any part of the Voo toolchain.
---

# Voo compiler pipeline

Source of truth is the grammar file at `grammar/voo.ebnf`. If it does not exist, stop and ask the user for it. Do not invent syntax.

Layout: `src/lexer.rs`, `src/parser.rs`, `src/ast.rs`, `src/sema/`, `src/codegen/`, `src/diagnostics.rs`, `tests/valid/*.voo`, `tests/invalid/*.voo` (each with a `*.expected` diagnostic), `tests/conformance/`.

Tools on PATH: `cargo`, `cargo nextest`, `cargo clippy`, `wasm-tools` (validate/print), `wasmtime` (run). Targets: `wasm32-wasip1`, `wasm32-unknown-unknown`.

## Rules for every stage
- Finish a stage only when `cargo nextest run` and `cargo clippy -- -D warnings` are green.
- Every error is a structured diagnostic: code, message, span (file, line, col), optional hint. Never panic on user input.
- Add a fixture before the feature: one valid and one invalid `.voo` file per grammar rule.

## Stage 1: Lexer and parser
Generate the tokenizer and a recursive-descent parser directly from the grammar. Every grammar rule maps to one parser function. Verify against `tests/valid` (must parse) and `tests/invalid` (must fail with the expected diagnostic). Recover from errors at statement boundaries to report several errors per run.

## Stage 2: Typed AST and semantic analysis
Typed AST nodes carrying spans and resolved types. Implement scope resolution, symbol tables, and static type checking. Emit diagnostics for undefined names, redeclaration, and type mismatch, each with a stable error code so failures are self-correctable.

## Stage 3: Code generation and runtime
Lower the validated AST to the target. Default to WASM (emit with `wasm-encoder`, check with `wasm-tools validate`, run with `wasmtime`). If the user asks for an interpreter, implement a bytecode or tree-walking loop instead. Keep the runtime surface minimal: print, exit code, and whatever the grammar requires.

## Stage 4: Autonomous test-fix loop
After every change run `cargo nextest run`. Read the failing output, patch the root cause, rerun. Do not edit expected outputs to make a test pass unless the spec says the expectation is wrong. Stop when all conformance tests pass, or report the blocker.
