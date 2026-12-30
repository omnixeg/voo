# 01 Baselines to beat

Research date: 2026-12-30. Vendor-run benchmarks are labelled as such.

## 1. Key findings

- **The open-source field has converged.** Polars, DuckDB and DataFusion are columnar, vectorised, multi-threaded and optimiser-driven. On Polars' own PDS-H runs the top two are within about 1.2x to 1.5x of each other (vendor-run, Section 2).
- **ClickHouse leads ClickBench when data is loaded natively.** On one VM it is 2.8x to 5.0x faster than DuckDB, Polars and DataFusion (my sums, Section 2). Part of the gap may be storage format: ClickHouse and DuckDB use native storage, Polars and DataFusion read Parquet (not isolated here).
- **Why they are fast:** lazy plans with pushdown and pruning; cache-aware streaming execution (Polars says streaming beats its in-memory engine by up to 3-7x, citing CPU-cache misses); Arrow StringView; Parquet skipping; skipping partial aggregation when it does not help; specialised operators such as top-k per group.
- **Engine-level headroom is small.** The DataFusion team wrote that it "ran out of single 2x performance improvements several years ago" and gained over 30% across nine releases.
- **pandas is the slow baseline.** It was 94x behind the best engine at SF10 in Polars' run. pandas 3.0 adds Copy-on-Write and a default string dtype, which are copy and memory fixes rather than a new engine (my reading of the release notes).

## 2. Numbers

**Current versions** (PyPI and GitHub APIs, fetched 2026-12-30): Polars 2.2.0 (2026-11-24); DuckDB 2.0.1 (2026-11-20); pandas 3.1.2 (2026-11-30); PyArrow 27.0.0 (2026-12-21); DataFusion Python bindings 56.0.0 (2026-12-19); ClickHouse v26.8.81.5-lts (2026-12-30). For data.table only a development build, 1.18.99 (2026-12-30), was fetched; the CRAN release version is UNVERIFIED.

**ClickBench, c6a.4xlarge (16 vCPU), 43 queries.** Sum of best hot-run times, computed by me from the ClickBench result JSONs:

| System | Result date | Hot sum (s) | vs ClickHouse | Data size |
|---|---|---|---|---|
| ClickHouse (native) | 2026-12-30 | 9.01 | 1.0x | 9.0 GB |
| DuckDB (native) | 2026-12-12 | 24.88 | 2.8x | 20.5 GB |
| Polars (Parquet) | 2026-12-10 | 31.51 | 3.5x | 14.8 GB |
| DataFusion (Parquet) | 2026-12-12 | 44.94 | 5.0x | 14.8 GB |

**PDS-H, Polars-run (vendor), May 2025,** AWS c7a.24xlarge (96 vCPU), Polars 1.30.0, DuckDB 1.3.0, pandas 2.2.3. SF10 total time: Polars streaming 3.89 s, DuckDB 5.87 s, Polars in-memory 9.68 s, pandas 365.71 s (94x). SF100: DuckDB 19.65 s, Polars streaming 23.94 s, Polars in-memory 152.27 s.

**PDS-H and PDS-DS, Polars-run (vendor), page undated, fetched 2026-12-30,** 16 vCPU / 32 GB, Polars 2.0, DuckDB 2.0, DataFusion 54. Order is Polars / DuckDB / DataFusion. PDS-H SF10: 3.22 / 4.27 / 7.41 s. PDS-H SF100: 34.63 / 42.12 / 78.04 s (DataFusion Q18 out of memory, excluded). PDS-DS SF100: 85.83 / 98.59 / 198.48 s (Q67 and Q72 excluded). This ordering differs from the 2025 SF100 run above, so rankings depend on version and who ran the test.

**Project-reported:**
- DataFusion topped ClickBench for Parquet on 2024-11-16 (14 GB, 100 files, c6a.4xlarge). ClickBench improved over 30% from DataFusion 34 (Dec 2023) to 43 (Nov 2024).
- DataFusion's partitioned top-k per group was 3.08x to 5.32x faster than the sort-based plan on 10M rows (2026-12-11, PR #27197).
- DuckDB was #1 on ClickBench in-memory on 2025-10-09. After the 2025-10-26 rule change it is #1 open-source in hot runs, behind closed-source Umbra.
- DuckDB TPC-H SF100,000 on an i8g.48xlarge (192 cores, 1.5 TB RAM): median 1.19 h, geomean 1.13 h, about 7 TB spilled (2025-10-09).

**UNVERIFIED:** data.table timings (db-benchmark page fetched, a 2026-11-25 date seen, timings not extracted); pandas on ClickBench c6a.4xlarge (no result file); Arrow compute kernel speeds; DuckDB 2.0-dev on Vera results (2026-10-16 post, tables not read); any WASM numbers.

## 3. Implications for Voo

1. **Memory layout:** use Arrow-compatible columns, including StringView-style strings, so Voo interoperates with Polars, DuckDB, DataFusion and pandas 3.
2. **Execution model:** make plans lazy by default with predicate and projection pushdown. Polars attributes pandas' deficit to single-threaded execution and no optimiser.
3. **Streaming:** execute in cache-sized batches, not whole-column passes.
4. **Scope:** do not rebuild a general SQL engine. Target fused, specialised kernels for sort, top-k, groupby and correlation.
5. **Benchmarking:** use ClickBench and PDS-H, and run Polars 2.x and DuckDB 2.x on the same Colab machine. The published numbers use 16+ vCPUs, so only relative ratios transfer to 2 CPUs.
6. **WASM:** no fetched source measures WASM performance. UNVERIFIED.

## 4. Recommendation

Set the engineering target as **at least parity with the best of DuckDB 2.x and Polars 2.x** on a ClickBench subset and PDS-H, run on one machine. Build for it with a lazy plan compiled to fused, streaming Arrow kernels. Claim 10x or more only against pandas and on narrow fused workloads. Do not publish "100x over DuckDB" until it is measured.

**Main tradeoff:** this gives up the headline 100x claim against the best engines for credibility, because the evidence shows 1.2x to 2x gaps between them.

## 5. Open questions

- Do small-data, startup and binary-size wins exist (embedded, edge, browser)? None of the fetched sources measured them.
- What are the current data.table and db-benchmark timings? Neither was extracted.
- How fast is Arrow compute on sort, aggregate and correlation kernels in isolation?
- Do the Polars PDS-H ratios hold on 2 CPUs?
- What do DuckDB 2.0 and Vera achieve? The post was fetched, but the result tables were not read.
- Which sort and correlation algorithms beat the sort-based plans in current engines?

## 6. Sources

Fetched 2026-12-30:

- https://pypi.org/pypi/polars/json
- https://pypi.org/pypi/duckdb/json
- https://pypi.org/pypi/pandas/json
- https://pypi.org/pypi/pyarrow/json
- https://pypi.org/pypi/datafusion/json
- https://api.github.com/repos/ClickHouse/ClickHouse/releases/latest
- https://api.github.com/repos/duckdb/duckdb/releases/latest
- https://rdatatable.r-universe.dev/api/packages/data.table
- https://pola.rs/posts/benchmarks/
- https://polars.io/benchmarks/
- https://duckdblabs.github.io/db-benchmark/
- https://duckdb.org/2023/11/03/db-benchmark-update.html
- https://duckdb.org/2025/10/09/benchmark-results-14-lts.html
- https://duckdb.org/2026/10/16/nvidia-vera-benchmark.html
- https://datafusion.apache.org/blog/
- https://datafusion.apache.org/blog/2024/11/18/datafusion-fastest-single-node-parquet-clickbench
- https://datafusion.apache.org/blog/2026/12/11/topk-per-partition
- https://pandas.pydata.org/docs/whatsnew/v3.0.0.html
- https://arrow.apache.org/blog/
- https://raw.githubusercontent.com/ClickHouse/ClickBench/main/README.md
- ClickBench result JSONs under https://raw.githubusercontent.com/ClickHouse/ClickBench/main/: duckdb/results/20261212, polars/results/20261210, datafusion/results/20261212 and clickhouse/results/20261230, each as c6a.4xlarge.json.

Fetch failures: cran.r-project.org was unreachable. The data.table news page returned no text.
