# 04 - Group-by and aggregation engines

Research date: 2026-12-30. All figures come from pages fetched on that date. Anything I could not see in a fetched page is marked UNVERIFIED.

## 1. Key findings

- **Hash aggregation is the in-memory default.** DuckDB, DataFusion and the HyPer morsel paper all use two-phase, partitioned hash grouping. The morsel paper says hash-based algorithms are usually faster than sorting in main memory (my text extraction cut the sentence off). I found no fetched head-to-head hash-vs-sort aggregation benchmark: UNVERIFIED.
- **Two phases avoid a giant shared table.** Each thread pre-aggregates locally, then partitions are merged independently. HyPer flushes a fixed-size thread-local table into partitions when it fills, which absorbs heavy hitters. DuckDB radix-partitions on the group hash and only starts partitioning once a thread's table exceeds 10,000 rows, because partitioning has a cost.
- **Cache behaviour decides speed.** Few groups fit in cache and are fast. Many groups cause cache misses, and skew causes contention (morsel paper). DuckDB chose linear probing over chaining for cache locality and keeps hash bits in the pointer array so most mismatches skip the payload. HyPer tags pointers similarly and calls tagging very beneficial when most keys are unique.
- **Vectorized and compiled execution are close.** Kersten et al. (PVLDB vol. 11) find vectorization hides cache-miss latency better, while compilation needs fewer instructions and helps cache-resident workloads. Differences are "generally not very large". Vectorized group-by does extra work, such as shuffling tuples without a group into partitions.
- **Morsels.** Small input fragments are scheduled dynamically with work stealing, NUMA-local where possible. About 100,000 tuples per morsel was the paper's chosen trade-off.
- **High cardinality is a memory problem.** DuckDB (since 0.9.0) spills hash aggregation to disk. It puts temporary and persistent data in one buffer manager and uses a fixed-size-row page layout that recomputes pointers after reload. The goal is to avoid a "performance cliff" (ICDE 2024 paper).

## 2. Numbers

- **Morsel paper:** about 100,000 tuples per morsel; average speedup over 30 with 32 cores on TPC-H and SSB. Publication year is not in the fetched text: UNVERIFIED.
- **DuckDB external aggregation** (blog 2024-03-29, DuckDB 0.10.1, median of 3 runs, H2O.ai groupby 50 GB):
  - Query 10 (1 billion unique groups): 8.58 s on c6id.metal (256 GB, 64 cores) vs 264.14 s on a 16 GB, 8-core laptop (30.79x).
  - Query 7: 6.33 s vs 124.85 s.
  - Spark on c6id.metal: 603.05 s for the query the laptop ran in 264 s.
- **DataFusion 28.0.0** (blog 2023-08-05): 2-3x faster than 27.0.0 for queries with 10,000 or more groups. ClickBench hits has 99,997,497 rows and 24,070,560 distinct (UserID, SearchPhrase) pairs.
- **duckdblabs db-benchmark** (time.csv, batches 2026-10-30 to 2026-11-25), c6id.metal, run 2, 100M rows:
  - "sum v1 by id1" (100 groups): DuckDB 2.0.1 0.011 s; DataFusion 55.0.0 0.045 s; ClickHouse 26.11.1.921 0.047 s; Polars 2.1.0 0.050 s.
  - "sum v1 mean v3 by id3" (1,000,000 groups): DuckDB 0.277 s; ClickHouse 0.293 s; DataFusion 0.388 s; Polars 0.404 s.
- **Same id3 query at 1e9 rows** (about 10M groups by the benchmark's N/K construction, inferred; out_rows reported NA): ClickHouse 3.013 s; DuckDB 4.831 s; DataFusion 5.165 s; Polars 7.643 s on c6id.metal. On c6id.4xlarge, ClickHouse 19.44 s vs DuckDB 56.382 s.
- These timings are self-reported by benchmark submitters; I did not re-run them. I omitted the 1e9-row low-cardinality results (under 0.1 s) because they look implausibly fast: UNVERIFIED.
- DuckDB's vector size and the best pre-aggregation table size in bytes were not found in any fetched source: UNVERIFIED.

## 3. Implications for Voo

1. Make hash aggregation the default group-by. Do not build sort aggregation first; add it only if a measured workload needs it.
2. Make "thread-local pre-aggregation table, then radix-partitioned merge" the core runtime primitive.
3. Use open addressing with linear probing and hash tag bits stored beside the pointers or slots.
4. Define a fixed-size-row layout with relocatable variable-length data from day one. DuckDB's 2022 post listed out-of-core aggregation as future work and it shipped in 0.9.0, so a retrofit is costly.
5. Schedule work as morsels with work stealing. The Colab target has 2 CPUs, so NUMA tuning cannot be tested there; keep the scheduler interface NUMA-agnostic.
6. Set expectations by evidence. At 1M groups the leading engines sit within about 1.5x of each other (0.277-0.404 s), so a 100x win over them is not supported by this data. A large factor is plausible only against slow baselines, which I did not benchmark.
7. A compiler can specialize key types at compile time. Kersten et al. suggest the gain over vectorized execution is modest, so treat this as an experiment, not a promise.

## 4. Recommendation

Build radix-partitioned two-phase hash aggregation over morsels: cache-sized thread-local pre-aggregation tables, linear probing with tag bits, and a spillable fixed-size-row layout. The main tradeoff is up-front complexity, since spill-capable layout and buffer management must be designed in from the start, and results come out unordered. That is acceptable because ordering is a separate sort step.

## 5. Open questions

- How does hash aggregation compare with sort aggregation on current hardware, for both memory and speed?
- What pre-aggregation table size and vector size are best on the 2-CPU Colab target?
- Does the morsel model hold in WASM (threads, SIMD, memory limits in browsers and on edge)? I did not research this.
- Does a compiled language beat vectorized interpreters at aggregation?
- Why does DuckDB 2.0.1 trail ClickHouse at 1e9 rows with many groups on c6id.4xlarge (56 s vs 19 s)? Spilling is a guess: UNVERIFIED.
- How should skew beyond heavy-hitter pre-aggregation be handled?

## 6. Sources

- https://duckdb.org/2022/03/07/aggregate-hashtable.html
- https://duckdb.org/2024/03/29/external-aggregation.html
- https://hannes.muehleisen.org/publications/icde2024-out-of-core-kuiper-boncz-muehleisen.pdf
- https://db.in.tum.de/~leis/papers/morsels.pdf
- https://www.vldb.org/pvldb/vol11/p2209-kersten.pdf
- https://datafusion.apache.org/blog/2023/08/05/datafusion_fast_grouping
- https://duckdblabs.github.io/db-benchmark/
- https://duckdblabs.github.io/db-benchmark/time.csv
