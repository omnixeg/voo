# 18. Query planning and optimization

Research date: 2026-12-30.

## 1. Key findings

- **Lazy plus two plans is the norm.** Polars keeps a non-optimized and an optimized plan for every lazy query, prints both with `explain()`, and runs the optimized one on `collect`. Its streaming engine also exposes a separate physical plan.
- **Rule-based passes do most of the work.** Polars lists predicate, projection and slice pushdown, common subplan elimination, expression simplification (to a fixed point) and type coercion. DataFusion has `OptimizerRule` for logical plans and `PhysicalOptimizerRule` for physical ones, with a pass limit.
- **Cost-based is narrow.** Polars uses cardinality estimates for join order and group-by strategy; DataFusion uses heuristics plus a cost model for access path and join order; DuckDB's join-order rule reads table statistics.
- **Rule interaction is a real maintenance cost.** DataFusion's guide says two rules can undo each other on every pass, so the rule order decides the plan. Its remedy is to give one rule precedence and document it.
- **Fusion and push-based execution beat interpretation.** Databricks reported that hand-written fused code was an order of magnitude faster than Spark's Volcano iterator on a simple scan-filter-count query. DuckDB moved to push-based execution in 0.3.1.
- **Adaptive execution has two forms.** Spark AQE (on by default since 3.2.0, per the 4.3.0 docs) re-optimizes mid-query from shuffle statistics: it coalesces partitions, switches join strategy and splits skewed partitions. DataFusion dynamic filters pass runtime information between operators within one process (Top-K and hash-join filters pushed into scans).
- **Alternatives exist.** The egg library (POPL 2021) offers equality saturation instead of ordered rules; I found no query-plan benchmark for it. Substrait serializes relational plans across languages, and DataFusion supports it.

## 2. Numbers

| Claim | Value | Source, date | Status |
|---|---|---|---|
| PDS-H SF-10, 96 vCPU / 192 GB | Polars streaming 3.89 s; DuckDB 5.87 s; Polars in-memory 9.68 s; Dask 46.02 s; PySpark 120.11 s; pandas 365.71 s | Polars benchmark post, 2025-06-01 | Vendor-run; not independently reproduced |
| PDS-H SF-100, same machine | DuckDB 19.65 s; Polars streaming 23.94 s; Polars in-memory 152.27 s; PySpark 312.43 s; Dask 548.52 s | same | same |
| DuckDB optimizer on a taxi join query (M1 Max, 32 GB) | Unoptimized >24 h; hand-optimized 0.926 s; optimized 0.769 s | DuckDB optimizer post, 2024-11-14 | Vendor-run |
| DuckDB optimizer, 100M-row orders table | 2.266 s without, 0.259 s with | same | Vendor-run |
| DuckDB over 3 years (M1, 16 GB) | Full suite ~500 s down to under 35 s; "3-25x" by category | DuckDB over-time post, 2024-06-26 | Vendor-run |
| DataFusion dynamic filters on a join | 2.5 s (49.0.2) to 0.7 s (50.0.0), then 0.1 s with late materialization: "25x" | DataFusion blog, 2025-09-10 | Vendor-run; hardware not captured |
| DataFusion partitioned Top-K, 10M rows (M4 Max, median of 5) | 3.08x to 5.32x; e.g. 190.8 ms to 35.9 ms | DataFusion blog, 2026-12-11 | Vendor-run |
| Volcano vs hand-written loop | "an order of magnitude" | Databricks blog, 2016-05-23 | Spark 1.x era; no figure retrieved |
| Any ~100x end-to-end gain from optimization alone | None found | none | UNVERIFIED |

## 3. Implications for Voo

1. **Make lazy the default.** Eager operations are sugar over a lazy plan plus `collect`. Voo then gets optimization, plan printing and diagnostics from one IR.
2. **Use a typed, serializable logical plan.** Keep it separate from the physical plan, so FFI hosts and agents can inspect it and tools can exchange it. Substrait compatibility is worth evaluating.
3. **Start with a small rule set.** Predicate, projection and slice pushdown, constant folding, common subplan elimination. Run to a fixed point with a pass cap, and give every rule pair that can conflict a documented precedence (DataFusion's lesson).
4. **Add cost only where evidence exists.** Join order and group-by strategy, fed by statistics from the columnar format metadata (see 02).
5. **Fuse in the compiler.** Voo is a compiler, so lower pipelines of map, filter and aggregate into fused loops instead of interpreting operator trees.
6. **Execute in chunks, push-based.** Polars reports its in-memory engine becoming memory-bound at SF-100 while streaming did not.
7. **Adaptive v1 means dynamic filters.** They work within one process. Defer AQE-style re-planning, which depends on shuffles.
8. **Ship `explain` and an optimizer off switch.** DuckDB's with/without comparison shows whether each rule pays; the output doubles as structured diagnostics for agents.

## 4. Recommendation

Adopt a lazy typed logical-plan IR, a deterministic rule-based optimizer (pushdowns, simplification, common subplan elimination), and fused, push-based, chunked execution. Add statistics-driven join ordering and dynamic filters as the first two later features. Do not build a Cascades-style cost framework, e-graphs or AQE in v1.

**Main tradeoff:** rule-based planning will miss plans a cost-based or equality-saturation optimizer finds, especially on multi-join queries. It buys a small, predictable, debuggable optimizer that fits the footprint goals (13). Deferred execution also moves errors to `collect`, so Voo must carry source spans through plans (my inference).

## 5. Open questions

- How much of the 100x stretch goal can planning deliver? Reported gains here are 10x (DuckDB optimizer vs none, one query) and 25x (one DataFusion join), not end-to-end.
- What compile-time budget fits browser and embedded targets for fusion or JIT?
- How should the optimizer treat user functions and FFI calls, which are opaque to rewrites?
- Where do statistics come from for ad-hoc files without metadata?
- Fusion versus vectorization is unresolved: the Kersten et al. VLDB paper was fetched but not read (extraction unusable).

## 6. Sources

Fetched 2026-12-30:

- https://docs.pola.rs/user-guide/lazy/optimizations/
- https://docs.pola.rs/user-guide/lazy/query-plan/
- https://docs.pola.rs/user-guide/lazy/execution/
- https://pola.rs/posts/benchmarks/
- https://datafusion.apache.org/library-user-guide/query-optimizer.html
- https://datafusion.apache.org/user-guide/introduction.html
- https://datafusion.apache.org/blog/2025/06/15/optimizing-sql-dataframes-part-one/
- https://datafusion.apache.org/blog/2025/09/10/dynamic-filters/
- https://datafusion.apache.org/blog/2026/12/11/topk-per-partition/
- https://spark.apache.org/docs/latest/sql-performance-tuning.html
- https://duckdb.org/2024/11/14/optimizers.html
- https://duckdb.org/2024/06/26/benchmarks-over-time.html
- https://www.databricks.com/blog/2016/05/23/apache-spark-as-a-compiler-joining-a-billion-rows-per-second-on-a-laptop.html
- https://arxiv.org/abs/2004.03082
- https://substrait.io/
- https://www.vldb.org/pvldb/vol11/p2209-kersten.pdf (fetched; text not read)
