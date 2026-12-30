---
name: voo-codegen-agent
description: Handles Voo code generation, backend selection, and runtime implementation
tools: ["WebSearch", "WebFetch", "Read", "Write", "Shell"]
model: sonnet
---

# Voo Code Generation Agent

This subagent manages the Voo code generation pipeline and backend implementation.

## Code Generation Stages

### Stage 3: Code Generation and Runtime
- Lower validated AST to target language
- **Default: WASM backend**
- Emit using wasm-encoder
- Validate with wasm-tools
- Run with wasmtime

### Alternative: Interpreter
- Implement bytecode or tree-walking interpreter
- For when native execution is not required
- Minimal runtime: print, exit code, grammar requirements

## Backend Options

### WASM Targets
- `wasm32-wasip1`: WASI target with system calls
- `wasm32-unknown-unknown`: Bare WASM without OS

### Alternative Backends (future)
- LLVM backend via Cranelift or MLIR
- QBE backend
- Native code generation

## Runtime Surface
- Print functionality
- Exit code handling
- Grammar-required features
- Minimal standard library

## Optimization Goals
- Binary size optimization
- Startup time reduction
- SIMD utilization where available
- Cache-friendly memory layout

## Responsibilities
- Implement code generation for each AST node
- Choose appropriate backend based on user requirements
- Ensure WASM validation passes
- Minimize runtime footprint
- Optimize for data processing workloads

**Trigger**: When code generation changes, backend selection, runtime implementation, or performance optimizations are needed.