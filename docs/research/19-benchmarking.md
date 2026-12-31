# 19. Benchmark methodology

Date: 2026-12-31. Method note: WebSearch/WebFetch were not available in this session, so pages were fetched with curl and read as text. Nothing was benchmarked locally.

## 1. Key findings

- TPC-H and TPC-DS are the formal standards, but both have recently changed. TPC-H has a V3 whose main change is a 1,000x multiplier on the price/performance metric. TPC-DS V4 adds a Dynamic Pricing Model, and V4 results are not comparable with earlier versions.
- Most open engine comparisons are not TPC-compliant. Polars' "PDS-H" is derived from TPC-H and says its results are not comparable to published TPC-H results.
- ClickBench has the most explicit methodology: one 100M-row flat table, 43 queries, three runs each, and stated rules for caching, cold/hot runs and missing results.
- H2O db-benchmark (now run by DuckDB Labs) tests groupby and join on in-memory data at three sizes. Its runs are slow and it needs a large machine.
- Free Colab is a poor timing platform. Google says resources are not guaranteed, limits are unpublished and hardware fluctuates.
- The baseline sets the size of any speedup claim. In Polars' own benchmark pandas was about two orders of magnitude slower than the optimized engines, so a 100x win over pandas proves little.

## 2. Numbers

| Item | Value | Source, date |
|---|---|---|
| TPC-H tools | v3.0.1 | tpc.org specs page, fetched 2026-12-31 |
| TPC-DS tools | v4.0.0 | same page, fetched 2026-12-31 |
| TPC-DS V4 pricing period | TLOAD + TPerformance | tpc.org/tpcds, fetched 2026-12-31 |
| ClickBench dataset | 99,997,497 rows, 43 queries, one flat table | ClickBench README, fetched 2026-12-31 |
| ClickBench runs | 3 per query; hot = min of runs 2 and 3; cold = run 1 plus startup time | same |
| ClickBench default machine | AWS c6a.4xlarge, 500 GB gp2 | same |
| ClickBench "Combined" score | geometric mean, weights load 10%, size 10%, cold 20%, hot 60% | same |
| ClickBench failed query | penalty: 300 s, then multiplied by 2 (so 600 s minimum; re-verified 2026-12-31) | same |
| ClickBench quickest reproduction | "as little as 20 minutes" (README claim) | same |
| db-benchmark sizes | 1e7, 1e8, 1e9 rows (0.5, 5, 50 GB) | DuckDB Labs report, fetched 2026-12-31 |
| db-benchmark machines | c6id.metal (128 cores, 250 GB RAM) and c6id.4xlarge | report and README |
| db-benchmark run time | about 70.9 h; report generated 2026-11-25 | report page |
| Polars PDS-H (May 2025) | c7a.24xlarge (96 vCPU, 192 GB); SF10 and SF100; Polars streaming "up to 3-7x" faster than in-memory | pola.rs post |
| Colab limits | max about 12 h free (Pro+ up to 24 h); GPU types vary; limits unpublished | Colab FAQ, fetched 2026-12-31 |
| Colab CPU count | 2 CPUs (project brief); RAM size UNVERIFIED | BRIEF.md |
| TPC-H: 22 queries, 8 tables; TPC-DS: 99 queries | UNVERIFIED (from memory, not on fetched pages) | none |
| DuckDB TPC-H extension docs | UNVERIFIED (the URL returned only a redirect) | none |

## 3. Implications for Voo

- Treat Voo as a language, not a SQL engine. Its suite must express each workload in Voo code and compare against DuckDB, Polars and pandas on identical data and machine.
- Name any TPC-derived queries "PDS-style", following Polars. Do not claim TPC-H results.
- Copy ClickBench's rules: three runs, cold and hot reported separately, result caches disabled, failures scored as penalties and never dropped, and a geometric mean of per-query ratios.
- Report a ratio against the same engine in the same session. Absolute seconds on Colab are not comparable across days.
- Run only what fits a 2-CPU session: 1e7 to 1e8 rows and SF1 to SF10. Treat 1e9 rows as out of scope unless a larger machine is rented.
- Record versions, CPU model, thread count, OS and data checksums with every result, and verify output correctness before timing.
- Include end-to-end timing (load, execute, write) next to kernel timing, as ClickBench does with its back-to-back rule. Microkernels alone can overstate a speedup.

## 4. Recommendation

Build "Voo-Bench" as a three-layer suite and publish only ratios to DuckDB and Polars:

1. **Kernels:** sort, group-by aggregate, join and Pearson correlation on synthetic data (db-benchmark shapes) at 1e7 and 1e8 rows.
2. **Analytics:** a ClickBench-style subset on the public `hits.parquet`, plus PDS-style TPC-H queries at SF1 and SF10.
3. **Reporting:** ClickBench rules throughout, with a geometric-mean ratio per layer.

The "100x" goal is judged only against DuckDB or Polars on the same hardware. Pandas is shown for reference only.

Main tradeoff: this suite is not comparable to official TPC numbers and covers fewer SQL features than the full TPC suites. In return it is cheap to run on 2 CPUs and hard to game.

## 5. Open questions

- What are Colab's actual RAM, CPU model and noisy-neighbour variance? We should measure and repeat across sessions.
- Is a GPU runtime available, and is it worth benchmarking at all?
- Is it acceptable to use the "TPC-H" name for derived queries? The TPC fair-use rules were not checked.
- ClickBench lists missing concurrency testing as a limitation, yet its shared driver has a concurrent-QPS test. Which one applies to current results?
- How will Voo code for each query be written fairly (idiomatic Voo versus hand-tuned)?
- Should footprint and startup time (see doc 13) become scored metrics?

## 6. Sources

- https://www.tpc.org/tpch/
- https://www.tpc.org/tpcds/
- https://www.tpc.org/information/about/abouttpc.asp
- https://www.tpc.org/tpc_documents_current_versions/current_specifications5.asp
- https://raw.githubusercontent.com/ClickHouse/ClickBench/main/README.md
- https://raw.githubusercontent.com/duckdblabs/db-benchmark/master/README.md
- https://duckdblabs.github.io/db-benchmark/
- https://pola.rs/posts/benchmarks/
- https://research.google.com/colaboratory/faq.html
