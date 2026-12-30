# 11 Language design for data work

Research date: 2026-12-30. Only pages fetched today are cited. Unconfirmed items are marked UNVERIFIED.

## 1. Key findings

- **Array languages are fast through dense primitives, but niche.** BQN says it suits "number crunching at a single-CPU scale" and that CBQN "beats the fastest array languages much of the time, but not always" (self-description, no figures). BQN primitives have no side effects except errors, and primitive-only code describes finite computations. Uiua, a stack-based tacit array language, is pre-1.0.
- **q/kdb+ is the proven array-plus-SQL design.** qSQL provides `select`, `exec`, `update` and `delete` templates with Select, By and Where phrases. Each q type has its own null and infinity literals (0Nj, 0Wj, 0Ni). Commercial licensing limits reach (my reading; a free KDB-X Community Edition licence exists).
- **Query DSLs are converging on pipelines.** BigQuery pipe syntax is a linear GoogleSQL extension: operators apply in any order, any number of times, and cost and optimise like the equivalent standard query. PRQL is "a linear pipeline of transformations" that compiles to SQL. Malloy adds a semantic model over SQL and calls itself a work in progress.
- **Polars separates lazy expressions from contexts.** The same expression can give different results in different contexts.
- **Nulls: validity bitmaps are the settled column design.** Arrow and Polars both use them, and Arrow lets arrays with zero nulls skip the bitmap. Polars treats NaN as a valid float, distinct from missing. Julia's `missing` propagates only through opted-in functions, follows three-valued logic, and throws a `TypeError` in boolean context.
- **Units are compile-time.** F# units of measure apply to floats and signed integers, are erased at run time and do not affect performance.

## 2. Numbers

All fetched 2026-12-30 from GitHub, crates.io, PyPI or the vendor page.

| Item | Value |
|---|---|
| Polars | py-2.2.0, 2026-11-24 |
| DuckDB | v2.0.1, 2026-11-20 |
| PRQL | 0.13.14, 2026-07-24 |
| Uiua | 0.19.1, 2026-09-03 |
| CBQN | tag v0.12.0, tagged commit 2026-06-28 |
| Dyalog APL | 21.0 "now available" (no date on page) |
| Arrow columnar docs | v27.0.0 |
| BigQuery pipe syntax | default for all users from 2025-02-04 |
| `uom` (Rust units) | 0.38.0, 2026-02-14; 16,499,551 total downloads |
| Pint (Python units) | 0.26.2, 2026-10-19 |

- **CBQN vs Dyalog vs k speed ratios: UNVERIFIED** (benchmark page returned 404).
- **LLM token cost of glyph vs ASCII syntax: UNVERIFIED** (not measured).
- **Shakti (k9) performance claims: UNVERIFIED** (page had no readable text).
- Engine-level baselines are in `01-baselines.md`.

## 3. Implications for Voo

1. **Make the pipeline the core syntax.** A linear `source |> op |> op` form is the convergent design, has a small grammar, and is easy for LLMs to generate and for tools to diagnose.
2. **Lower pipelines to a lazy, typed, columnar IR** with whole-plan optimisation, as Polars does. Speed comes from the engine, not the glyphs.
3. **Keep whole-column array primitives under the pipeline,** with ASCII names. Whether glyphs save tokens is untested (UNVERIFIED).
4. **Nullable by type, bitmap-backed and Arrow-compatible,** to share buffers across languages. Keep NaN distinct from null, use three-valued logic, and make boolean use of a nullable an explicit error.
5. **Units as optional, erased compile-time types** over numeric columns.
6. **Treat SQL as a compile target and import path,** not the surface language.
7. **Make primitives total and side-effect-free,** as in BQN, to help fusion, parallelism and agent-safe execution.

## 4. Recommendation

**Adopt a pipe-first, statically typed, nullable-columnar language:** `|>` pipelines of ASCII operators over typed columns, lowered to a lazy vectorised IR with Arrow-compatible nulls and erased units. Do not copy APL/K glyph syntax.

**Main tradeoff:** we give up the terseness and general N-dimensional model of APL/K/BQN. Non-tabular numerics will need a second, array-primitive layer designed later. In return we get a grammar that suits LLMs and diagnostics, and a direct mapping onto Arrow.

## 5. Open questions

- Do glyphs or ASCII names cost fewer tokens, at what accuracy?
- Are CBQN and Dyalog faster than columnar engines on Voo's workloads? No figures obtained.
- How do erased units interact with nulls and Arrow schemas?
- Should integers use bitmap nulls only, or also q-style sentinels for speed?
- Which DuckDB friendly-SQL features are worth borrowing? (Page not retrieved.)

## 6. Sources

Fetched successfully:

- https://mlochbaum.github.io/BQN/
- https://mlochbaum.github.io/BQN/doc/primitive.html
- https://mlochbaum.github.io/BQN/implementation/index.html
- https://api.github.com/repos/dzaima/CBQN/tags
- https://api.github.com/repos/dzaima/CBQN/commits/b4db324a
- https://www.dyalog.com/
- https://code.kx.com/q/
- https://code.kx.com/q/basics/datatypes/
- https://code.kx.com/q/basics/qsql/
- https://code.kx.com/q/learn/install/
- https://api.github.com/repos/uiua-lang/uiua/releases/latest
- https://api.github.com/repos/pola-rs/polars/releases/latest
- https://api.github.com/repos/duckdb/duckdb/releases/latest
- https://prql-lang.org/
- https://api.github.com/repos/PRQL/prql/releases/latest
- https://cloud.google.com/bigquery/docs/pipe-syntax-guide
- https://cloud.google.com/blog/products/data-analytics/simplify-your-sql-with-pipe-syntax-in-bigquery-and-cloud-logging
- https://arrow.apache.org/docs/format/Columnar.html
- https://docs.julialang.org/en/v1/manual/missing/
- https://docs.pola.rs/user-guide/expressions/missing-data/
- https://docs.pola.rs/user-guide/concepts/expressions-and-contexts/
- https://learn.microsoft.com/en-us/dotnet/fsharp/language-reference/units-of-measure
- https://docs.malloydata.dev/documentation/
- https://crates.io/api/v1/crates/uom
- https://pypi.org/pypi/pint/json

Not usable: aplwiki.com (403), bencharray table (404), CBQN releases and readme (404), DuckDB friendly-SQL pages (no content), uiua.org (needs JavaScript), shakti.com (no text).
