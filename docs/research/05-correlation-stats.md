# 05 - Correlation and statistics kernels

## 1. Key findings

- **Naive sum-of-squares formulas are unsafe.** The Wikipedia variance-algorithms page shows the textbook formula returning a negative variance (-170.67) on a shifted sample whose true variance is 30, while the two-pass algorithm stays correct. The cause is catastrophic cancellation.
- **Welford is the standard streaming fix, and it merges.** The same page gives a pairwise combine (Chan): `M2 = M2a + M2b + delta^2 * na*nb/n`. This lets a dataset be split, processed in parallel, then merged. It says the approach extends to covariance and, via Pebay, to arbitrary-order central moments and weighted data. It also warns that Chan's mean-combining formula is unstable in some regimes; I did not capture the exact condition (UNVERIFIED).
- **Production engines already split "fast" from "stable".** ClickHouse ships `corrStable` as a separate function. It is "slower than `corr` but produces a more accurate result" (no figures given). DuckDB's current docs list `corr`, `covar_pop`, `covar_samp` and `regr_r2`.
- **Sketches are mature and mergeable.** DuckDB documents `approx_count_distinct` as HyperLogLog and `approx_quantile` as T-Digest. Redis HLL and Apache DataSketches HLL both support union. t-digest (Dunning and Ertl, arXiv 2019) gives accuracy relative to max(q, 1-q), so tails are precise, and digests merge.
- **Rolling windows and SIMD kernels:** I found no fetched source that benchmarks either. Anything below on those topics is design reasoning, not evidence.

## 2. Numbers

| Item | Value | Source, date |
|---|---|---|
| Redis HLL | up to 12 KB, standard error 0.81% | redis.io docs, fetched 2026-12-30 (page date UNVERIFIED) |
| DataSketches HLL | lgK 4..21; default HLL_4 is the most compressed and slightly slower, especially on union; base RSE 0.0065 at lgK=14 | datasketches.apache.org, fetched 2026-12-30 (page date UNVERIFIED) |
| DataSketches HLL map | about 10 bytes per key on average; 100M keys used about 1.4 GB (author's use case) | same site, fetched 2026-12-30 |
| DataSketches Theta-Alpha | about 6.5 ns/update at best (this is not HLL; HLL speed figure not captured: UNVERIFIED) | same site |
| t-digest paper | submitted 11 Feb 2019, 22 pages | arxiv.org/abs/1902.04023 |
| t-digest README | "part per million" accuracy at extreme quantiles; `MergingDigest` needs no allocation after creation; `FloatHistogram` about 5 ns/point, 80 counters for a 10^6 dynamic range at about +/-10% bins | tdunning/t-digest README, fetched 2026-12-30 (README date UNVERIFIED) |
| Rust crates | `tdigest` 1.1.1 (2026-12-22); `hyperloglogplus` 0.4.1 (2022-06-13); `hyperloglog-rs` 0.1.56 (2023-12-26); `streaming-stats` 0.2.3 (2020-01-15); `statrs` 0.19.1 (2026-08-11); `wide` 1.8.0 (2026-12-13); `pulp` 0.22.3 (2026-06-20); `sketches-ddsketch` 0.4.2 (2026-10-25) | crates.io API, 2026-12-30 |
| `std::simd` | tracking issue rust-lang/rust#86656 is open, last updated 2026-08-12; still behind `portable_simd` | GitHub API, 2026-12-30 |
| WASM SIMD status | my fetch of the features page showed no SIMD row: UNVERIFIED | webassembly.org/features |
| Speed of stable vs naive correlation, or SIMD speedup of any stats kernel | not found: UNVERIFIED | - |

## 3. Implications for Voo

1. **State, not a formula.** `corr`, `cov` and `var` should share one mergeable accumulator: `(n, mean_x, mean_y, M2_x, M2_y, C_xy)`. Merge uses the Chan/Pebay combine.
2. **Stable by default.** Do not copy the fast-but-unstable `corr` and stable-variant split. A language aiming at correctness should not make users pick the safe one by name.
3. **Parallel and SIMD structure.** Give each SIMD lane or thread its own accumulator and merge at the end. This is a design inference from the merge property and needs benchmarking, because the lane-merge cost is unmeasured.
4. **Rolling windows.** Prefer panes or blocks of mergeable states over add/remove updates, because subtracting from a running state may accumulate error. This is unverified here and needs an accuracy test.
5. **Sketches as library types.** HLL (a precision parameter like lgK, mergeable) and t-digest (compression parameter, mergeable) should be first-class aggregates alongside exact ones. Serialization should be stable so sketches can cross language boundaries.
6. **SIMD portability.** On stable Rust 1.94.1, `std::simd` is not an option. Use `wide` or `pulp`, or hand-written intrinsics behind a thin layer, and keep a scalar fallback for WASM.

## 4. Recommendation

Adopt the **centered co-moment accumulator with pairwise merge** as Voo's single core for covariance, correlation, variance and rolling windows. Build SIMD and parallel execution on top of it as per-lane states merged at the end. Add HLL and t-digest as separate mergeable sketch types.

**Main tradeoff:** the stable update costs more arithmetic than naive sums (it needs a division or equivalent per update), so it may lose some raw throughput. ClickHouse documents the same speed cost for its stable variant. The size of the penalty is unknown. Measure it on the Colab session (2 CPUs) before any speed claim, and do not assume the 100x stretch goal applies to this workload.

## 5. Open questions

- How much slower is the Welford/co-moment update than naive sums, scalar and SIMD, on the Colab CPUs?
- Does a block-wise two-pass variant (block means first, then centered sums) vectorize better and still merge correctly?
- Which rolling-window scheme (panes, two-stack, add/remove) gives acceptable error on long windows?
- Is the instability condition for Chan's mean formula relevant to the count ratios Voo will see?
- Does stable `wide`/`pulp` SIMD cover the WASM target, and is SIMD supported by the chosen runtime (wasmtime 47)?
- Which HLL/t-digest parameters and wire format should Voo fix, and should it be compatible with DataSketches or DuckDB?

## 6. Sources

Fetched on 2026-12-30:

- https://en.wikipedia.org/wiki/Algorithms_for_calculating_variance
- https://redis.io/docs/latest/develop/data-types/probabilistic/hyperloglogs/
- https://datasketches.apache.org/docs/HLL/HllSketches.html
- https://datasketches.apache.org/docs/HLL/HllMap.html
- https://arxiv.org/abs/1902.04023
- https://raw.githubusercontent.com/tdunning/t-digest/main/README.md
- https://clickhouse.com/docs/sql-reference/aggregate-functions/reference/corrstable
- https://duckdb.org/docs/2.0/sql/functions/aggregates.html (reached by redirect from the stable docs URL)
- https://webassembly.org/features/
- https://crates.io/api/v1/crates/ (tdigest, hyperloglogplus, hyperloglog-rs, streaming-stats, statrs, wide, pulp, sketches-ddsketch)
- https://api.github.com/repos/rust-lang/rust/issues/86656
