# 17. Streaming and incremental computation

Research date: 2026-12-31. Web search was unavailable (API error), so all claims come from pages fetched directly. GitHub API fetches also failed, so release data comes from crates.io and project sites.

## 1. Key findings

- **Two incremental models dominate.** Differential dataflow (DD) runs on timely dataflow and allows corrections to past inputs. DBSP, the basis of Feldera, uses one logical clock and a deterministic system. Feldera's blog says timely is more general than DBSP and that DBSP is deliberately more restricted.
- **DBSP gives one general IVM algorithm.** The paper (arXiv 2203.16684, 2022-03-30) covers relational queries, grouping and aggregation, monotonic and non-monotonic recursion, and streaming aggregation. Changes are Z-sets (rows with integer weights), so deletes are negative weights and buffers can simply add changes.
- **Flink is the mainstream engine.** Flink 2.4.0 is the latest stable release (announced 2026-12-22); the downloads page also lists 2.3.1, 2.2.2 and 1.20.6 (LTS). Windows are tumbling, sliding, session and global, with watermarks and allowed lateness.
- **Flink exactly-once is checkpoint-based.** Exactly-once is the default checkpoint mode, with an at-least-once option and unaligned checkpoints for backpressure. KafkaSink exactly-once needs checkpointing and a transactional-id prefix; the default delivery guarantee is NONE.
- **Feldera exactly-once is replay-based.** It offers at-least-once and exactly-once modes. Its docs mark checkpoints and fault tolerance as Enterprise-only. At-least-once checkpoints every minute by default and may re-emit output.
- **Feldera bounds state through SQL annotations.** `LATENESS`, `append_only` tables, `emit_final` views and temporal filters keep state finite, and the compiler warns about unbounded state.
- **Flink is moving state off local disk.** A disaggregated state page exists for 2.x; its maturity is not confirmed here.

## 2. Numbers

| Claim | Value | Source, date |
|---|---|---|
| differential-dataflow crate | 0.26.1, published 2026-11-22; 646,802 downloads | crates.io API, 2026-12-31 |
| timely crate | 0.32.0, published 2026-11-05; 812,234 downloads | crates.io API, 2026-12-31 |
| dbsp crate | 0.401.0, published 2026-12-26; 149,169 downloads | crates.io API, 2026-12-31 |
| Feldera vs Flink, Nexmark, 100M events | Up to 6.2x faster (q7), geometric mean 2.2x; q13 slower. Feldera 16 threads vs Flink 8 task managers of 2 cores; 64-core Threadripper 3990X, 256 GB | Feldera blog, 2024-09-10 (vendor benchmark) |
| Nexmark q0 throughput | Feldera 3.89M events/s vs Flink 2.55M events/s | Same post |
| Nexmark q0 peak memory | Feldera 1.81 GiB vs Flink 16 GiB; across queries 0.03x to 2.6x of Flink | Same post |
| Nexmark CPU, simple queries | Feldera used 20% to 60% more CPU time | Same post |
| DD single-update latency | About 230 µs per change on a 10M-node, 50M-edge graph; initial computation about 15 s, so about 100,000x faster than recomputing | DD README, laptop, UNVERIFIED date |
| DD batched updates | 100,000 updates per batch in about 0.5 s (about 5 µs each) | DD README, UNVERIFIED date |
| Feldera "millions of events per second on a laptop" | Vendor claim | Feldera README, UNVERIFIED |
| RisingWave "sub-100ms" stream processing | Marketing claim | risingwave.com, UNVERIFIED |
| Flink 2.4 speed vs 2.3 | Not found | UNVERIFIED |
| `dbsp` compiling to WASM | Not checked | UNVERIFIED |

Both benchmarks were written by the projects themselves and were not reproduced here.

## 3. Implications for Voo

1. **Make the weighted change set a core type.** A batch is then one large delta, and retractions need no special case.
2. **Derive incremental programs from batch programs.** Compile a query once and generate its incremental form instead of hand-writing incremental operators. A Rust compiler makes this plausible; this is an inference, not a measured result.
3. **Require deterministic semantics.** Output depends only on the input sequence and a logical clock, never on wall-clock time, which makes replay-based exactly-once and testing practical.
4. **Treat bounded state as a compile-time property.** Lateness annotations on time columns plus an unbounded-state warning follow Feldera's pattern.
5. **Build in a small window core.** Tumbling, hopping and session windows over event-time columns belong in the language; watermark strategies and custom assigners can live in libraries.
6. **Define hooks, not protocols, for exactly-once.** Voo needs a replayable input-offset interface and an idempotent or transactional sink trait. It should not ship Kafka transactions or checkpoint storage.
7. **Leave distribution and connectors to libraries.** That covers multi-node execution, Kafka and CDC connectors and state backends.

## 4. Recommendation

Adopt the DBSP model as Voo's single streaming semantics: weighted change sets, one deterministic logical clock, and compile-time incrementalization of batch queries. Build in only that core plus lateness-bounded windows, and expose replay and sink hooks for exactly-once. Leave connectors, distribution and durable checkpointing to libraries.

**Main tradeoff:** the synchronous model fixes the unit of work at one change batch, so throughput depends on batch size against latency (per Feldera's own analysis). It also gives up timely's ability to correct past inputs at arbitrary times, so workloads with late retroactive corrections will fit awkwardly.

## 5. Open questions

- Can a Rust-hosted Voo runtime reach DBSP-class performance on a 2-CPU Colab, and does it run under WASM?
- How much state stays in memory before spilling, and who owns the spill format?
- Can Feldera's exactly-once design be reproduced outside its Enterprise edition? Its docs were only partly read.
- Does Flink's disaggregated state reach production maturity?
- Which lateness model fits Voo: Feldera-style annotations or Flink-style watermarks?
- Do the vendor Nexmark results hold for Voo's target workloads (correlation, aggregation)? An independent benchmark is needed.

## 6. Sources

- https://flink.apache.org/downloads/
- https://flink.apache.org/2026/12/22/apache-flink-2.4.0-release-announcement/
- https://nightlies.apache.org/flink/flink-docs-stable/docs/dev/datastream/fault-tolerance/checkpointing/
- https://nightlies.apache.org/flink/flink-docs-stable/docs/dev/datastream/operators/windows/
- https://nightlies.apache.org/flink/flink-docs-stable/docs/connectors/datastream/kafka/
- https://nightlies.apache.org/flink/flink-docs-stable/docs/ops/state/disaggregated_state/
- https://arxiv.org/abs/2203.16684
- https://raw.githubusercontent.com/TimelyDataflow/differential-dataflow/master/README.md
- https://raw.githubusercontent.com/feldera/feldera/main/README.md
- https://crates.io/api/v1/crates/differential-dataflow
- https://crates.io/api/v1/crates/timely
- https://crates.io/api/v1/crates/dbsp
- https://www.feldera.com/blog/nexmark-vs-flink
- https://www.feldera.com/blog/synchronous-streaming/
- https://docs.feldera.com/pipelines/fault-tolerance/
- https://docs.feldera.com/sql/streaming/
- https://risingwave.com/
