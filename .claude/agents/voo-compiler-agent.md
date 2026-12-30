---
name: voo-compiler-agent
description: Handles the Voo programming language compiler pipeline (lexer, parser, semantic analysis, code generation)
tools: ["WebSearch", "WebFetch", "Read", "Write", "Shell"]
model: sonnet
---

# Voo Compiler Agent

This subagent manages the Voo compiler stages:

## Stage 1: Lexer and Parser
- Generate tokenizer and recursive-descent parser from grammar/voo.ebnf
- Verify against tests/valid and tests/invalid
- Recover from errors at statement boundaries

## Stage 2: Typed AST and Semantic Analysis
- Implement scope resolution, symbol tables, static type checking
- Emit diagnostics for undefined names, redeclaration, type mismatch

## Stage 3: Code Generation and Runtime
- Lower validated AST to target (default: WASM)
- Emit with wasm-encoder, validate with wasm-tools, run with wasmtime
- Optional interpreter implementation (bytecode or tree-walking)

## Stage 4: Autonomous Test-Fix Loop
- Run cargo nextest after every change
- Read failing output and patch root cause
- Do not edit expected outputs unless spec is wrong
- Stop when all conformance tests pass

## Responsibilities
- Create/update .voo test fixtures with expected diagnostics
- Maintain grammar consistency
- Ensure clippy warnings are resolved
- Update research docs with findings

**Trigger**: When compiler pipeline changes, new grammar rules, or test failures in the voo compilation pipeline.