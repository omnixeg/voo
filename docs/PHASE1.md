# Phase 1 front end (2026-12-31)

Status: partial. Lives in `front/`, a separate crate (own workspace). It does not touch the root `Cargo.toml`, `src/main.rs` or `grammar/voo.ebnf` that another session created; that grammar describes a generic imperative language and conflicts with the pipe-first design in `docs/PLAN.md`. Decide which design wins.

## What exists
- Lexer, recursive-descent parser with error recovery, typed checker, lazy plan IR, `voo check [--json] [--fix]`, `voo plan`. Grammar: `front/grammar/voo.ebnf`.
- Diagnostics: stable codes (E0001 E0002 E0003 E0100 E0101 E0200 E0201 E0202 E0203 E0204 E0205 E0206 E0207 E0208 E0209 E0210 ), byte and line/column spans, notes, and fixes marked MachineApplicable or MaybeIncorrect. `--fix` applies only MachineApplicable fixes.
- `voo plan` prints the operator tree top-down.
- Tests: 22 valid and 33 invalid fixtures (update 2027-01-01: the directories now hold more, see `front/tests/valid` and `front/tests/invalid`) (each invalid file declares its expected codes), fix round-trip, JSON shape, caret alignment, and a deterministic fuzz test of about 4,000 mutated inputs through every public path (no panics). Run `cd front && cargo test`. A mutation check confirmed a wrong expected code makes the test fail.

## Exit criterion (plan phase 1)
- Met: all 5 benchmark workloads parse and type-check (`tests/valid/bench_w*.voo`); a seeded multi-error file reports every error in one pass with codes and applicability (`i15`).
- Not met: token counts for ASCII vs glyph syntax. No tokenizer was available, so this stays UNVERIFIED.

## Limits
- The language covers table declarations, pipelines (filter, sort, limit, select, mutate, group, agg, write) and expressions, including `is_null` and `coalesce`. String functions were added later (see PHASE2.md). No joins or user functions. Aggregates over expressions were added after this phase (see PHASE2.md). Added after this phase: `mutate`, `is_null`, `coalesce` (see PHASE2.md).
- Aggregate type rules (e.g. sum of u32 is u64) are my choice and not validated against DuckDB or Polars.
- Execution was added in Phase 2 (`voo run`, see PHASE2.md). Written here: `voo plan` shows the operator tree only; the only optimizer rule is projection pushdown.
- Fuzzing proves no panics on those inputs, not correctness of every diagnostic.
