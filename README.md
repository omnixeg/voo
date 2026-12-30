# Voo Programming Language

A new programming language optimized for data processing, AI agent integration, and cross-platform deployment.

## Vision
- Lightest and fastest language for data processing: sorting, arranging, correlations, aggregation, analysis
- Modern and cross-platform (desktop, server, browser, edge, embedded)
- Interoperable with any programming language
- First-class for AI agents (tool use, structured diagnostics, token-efficient, LLM-friendly syntax)
- Aware of post-quantum cryptography and tiny/on-device LLMs

## Goals
- Beat existing tools by a large factor (stretch goal ~100x on selected workloads)
- Minimal runtime footprint
- Support for multiple targets: WASM, native, embedded

## Project Structure

```
voo-programming-language/
├── .claude/              # Claude Code subagents configuration
│   ├── agents/           # Individual subagent definitions
│   ├── settings.json     # Subagent configuration
│   └── collaboration-state.json  # Coordination state
├── BRIEF.md              # Project brief and goals
├── docs/                 # Documentation
│   ├── brief.md          # Project brief (goals, status)
│   └── research/         # Research topic documents (24 topics)
│       ├── 01-baselines.md
│       ├── 02-columnar-formats.md
│       └── ... (22 more)
│   └── research/logs/    # Research logs
├── grammar/              # Language grammar (EBNF format)
├── src/                  # Source code (compiler pipeline)
│   ├── lexer.rs          # Tokenizer (Stage 1)
│   ├── parser.rs         # Recursive-descent parser (Stage 1)
│   ├── ast.rs            # Abstract syntax tree (Stage 2)
│   ├── sema/             # Semantic analyzer (Stage 2)
│   ├── codegen/          # Code generator (Stage 3)
│   └── diagnostics.rs    # Error diagnostics
├── tests/                # Test suite
│   ├── valid/            # Valid .voo test files
│   ├── invalid/          # Invalid .voo test files with .expected diagnostics
│   └── conformance/      # Conformance test suites
├── tools/                # Tools and utilities
│   └── research/         # Research worker scripts and topics
│       ├── run.sh        # Research worker runner
│       ├── topics.txt    # Research topic list
│       └── worker.sh     # Research worker script
└── README.md             # This file
```

## Compiler Pipeline (4 Stages)

### Stage 1: Lexer and Parser
- Generate tokenizer and recursive-descent parser from grammar/voo.ebnf
- Verify against tests/valid and tests/invalid
- Recover from errors at statement boundaries

### Stage 2: Typed AST and Semantic Analysis
- Typed AST nodes with spans and resolved types
- Scope resolution, symbol tables, static type checking
- Emit diagnostics for undefined names, redeclaration, type mismatch

### Stage 3: Code Generation and Runtime
- Lower validated AST to target (default: WASM)
- Emit with wasm-encoder, validate with wasm-tools, run with wasmtime
- Optional: Implement bytecode/tree-walking interpreter

### Stage 4: Autonomous Test-Fix Loop
- Run cargo nextest after every change
- Read failing output, patch root cause
- Do not edit expected outputs unless spec is wrong
- Stop when all conformance tests pass

## Research Topics

The project conducts research across 24 domains, from baseline performance to agent-native language design. See docs/research/ for completed research documents.

## Getting Started

### Prerequisites
- Rust 1.94.1 or later
- wasm-tools
- wasmtime
- cargo-nextest
- cargo-clippy

### Building
```bash
# Stage 1: Lexer and parser
cargo build

# Run tests
cargo nextest run

# Check for clippy warnings
cargo clippy -- -D warnings
```

## Collaboration

This project uses Claude Code subagents for parallel development. Subagents are configured in `.claude/agents/` and coordinate through:
- Git repository for state synchronization
- Collaboration state file (.claude/collaboration-state.json)
- Individual subagent responsibilities defined in Markdown files

## License

MIT or Apache 2.0 (pending decision)