# 21. Scale-out and distribution

Research date: 2026-12-30. Figures are as published by the named source; most benchmarks are project-reported.

## 1. Key findings

- **Ballista (DataFusion) is the closest Rust-native analogue to Spark.** Its default "staged" mode splits queries at shuffle boundaries, writes shuffle files, re-runs failed tasks and applies adaptive query execution (AQE). An experimental "pipelined" mode streams record batches between stages over Arrow Flight, with nothing written to disk. A standalone mode runs scheduler and executor in-process, and Substrait and Flight SQL frontends exist as optional features.
- **Spark is moving the same way.** Its 4.3.0 release notes list concurrent stage scheduling and pipelined shuffles. They also list "local laptop mode" work that cuts fixed overhead on small data, with opt-in shuffle-free single-task execution for small queries.
- **Arrow Flight is the standard Arrow-native transport.** It is built on gRPC and the Arrow IPC format. A client calls `GetFlightInfo` to get endpoints, then calls `DoGet` per endpoint, which can run in parallel. Flight SQL layers SQL access on top of Flight.
- **Ray targets Python and AI workloads, not SQL engines.** Its docs describe a framework for scaling AI and Python applications from laptop to cluster. Release 2.61.0 turned token authentication on for every cluster and added experimental lineage-based fault tolerance in Ray Data.
- **Native accelerators are plugging into Spark rather than replacing it.** Comet runs Arrow-based native code inside Spark executors. The project's own posts say real pipelines saw smaller gains than TPC benchmarks, and sometimes none.
- **A single-node-first engine is adding scale-out only at extreme size.** DuckDB announced "DuckDB Scales" for workloads beyond 100 TB.

## 2. Numbers

| Claim | Value | Source, date | Status |
|---|---|---|---|
| Ballista vs Spark, 1 TB TPC-H-derived, staged | 2.3x faster (1.79x in 55.0.0) | Ballista 56.0.0 blog, 2026-11-29 | Project-reported. Hardware and method UNVERIFIED |
| Ballista pipelined mode, same benchmark | 3.6x faster, experimental | Same | Project-reported. UNVERIFIED |
| Ballista memory, most memory-intensive query | Same speed in 8 GiB as in 64 GiB | Same | Project-reported. UNVERIFIED |
| Ballista 56.0.0 | 259 commits, 27 contributors, on DataFusion 56.0.0. GitHub release published 2026-12-20 | DataFusion blog index, GitHub API | Verified |
| Comet vs Spark, TPC-DS 1 TB | About 1.8x faster, about 45% lower cost | Quoted from the Comet README in the Comet post, 2026-12-14 | Project-reported. README not read directly |
| DuckDB Scales | Scale-out beyond 100 TB. Open-source release planned H1 2027, initially in Amazon Athena | DuckDB blog, 2026-12-01 | Verified as an announcement, not a delivered product |
| Releases | Ray 2.61.0 on 2026-12-05. Arrow 27.0.0 on 2026-12-21 (233 resolved issues, 94 contributors) | GitHub API, Arrow blog | Verified |
| Spark 4.3.0 release date | Not established | Spark release notes | UNVERIFIED |
| Flight throughput vs ODBC/JDBC | No figure obtained. The 2019 post states a design goal only | Arrow blog, 2019 | UNVERIFIED |
| Data size at which one node stops being enough | No source fetched | n/a | UNVERIFIED |

## 3. Implications for Voo

1. **Partitionable operators from day one.** Sort, aggregate and correlation kernels should consume and produce independent partitions, so a future exchange (shuffle) operator can slot between them.
2. **Make the exchange an explicit plan node.** Ballista's stage-at-shuffle model is the pattern to copy. In-process exchange is the v1 implementation.
3. **Use Arrow IPC and Flight at the process boundary.** The same stream format serves FFI, files and network. Offer Flight SQL as the interop surface for JDBC/ADBC clients.
4. **Use a serializable plan IR.** Substrait support in Ballista suggests plans should be portable. Voo could target Substrait or a close subset.
5. **Keep user functions shippable.** This is a design inference, not a sourced finding: compiling UDFs to WASM modules would let them travel to remote workers.
6. **Do not build a scheduler, shuffle service or fault-tolerance layer in v1.** Those are the expensive parts of Spark and Ray, and the evidence here shows mature projects still reworking them.
7. **Benchmark honestly against Ballista and Spark local mode** on the same hardware, since distributed engines can lose on small data because of fixed overhead.

## 4. Recommendation

**Ship Voo single-node-first.** In v1, parallelism is multicore plus out-of-core only. Add an Arrow Flight / Flight SQL server and client, and an exchange-ready plan IR. Treat distribution later as an adapter: either feed Voo kernels into a Ballista-style executor or write a thin stage scheduler over the exchange node. Do not write a cluster runtime until single-node benchmarks are credible.

**Main tradeoff:** workloads beyond one machine are unserved in early versions, and the exchange abstraction costs design effort up front. Without it, a later retrofit is likely to be much harder.

## 5. Open questions

- At what dataset size and node specification does single-node Voo hit a wall on the target workloads (sort, aggregate, correlation)?
- How reproducible are the Ballista 2.3x and 3.6x results on other hardware and workloads?
- Should Voo embed in DataFusion/Ballista as an operator provider, or own its executor?
- Can WASM UDFs be sandboxed and shipped with acceptable overhead?
- What are real Flight throughput and latency numbers for large Arrow streams?
- What will DuckDB Scales' architecture look like once it is open-sourced?

## 6. Sources

- https://raw.githubusercontent.com/apache/datafusion-ballista/main/README.md
- https://datafusion.apache.org/blog/
- https://datafusion.apache.org/blog/2026/11/29/datafusion-ballista-56.0.0
- https://datafusion.apache.org/blog/2026/12/14/comet-spark-comparison
- https://arrow.apache.org/docs/format/Flight.html
- https://arrow.apache.org/docs/format/FlightSql.html
- https://arrow.apache.org/blog/
- https://arrow.apache.org/blog/2019/10/13/introducing-arrow-flight/
- https://docs.ray.io/en/latest/ray-overview/getting-started.html
- https://spark.apache.org/news/
- https://spark.apache.org/releases/spark-release-4-3-0.html
- https://duckdb.org/2026/12/01/duckdb-scales.html
- https://duckdb.org/news/
- https://api.github.com/repos/apache/datafusion-ballista/releases/latest
- https://api.github.com/repos/ray-project/ray/releases/latest
- https://api.github.com/repos/apache/arrow/releases/latest
- https://api.github.com/repos/apache/spark/tags?per_page=3
