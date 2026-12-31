# Phase 0 results (2026-12-31)

Status: partial. Three single-threaded kernels measured on native and wasm32-wasip1 against DuckDB 2.0.1 and Polars 2.2.0.
Reproduce with `bench/phase0/reproduce.sh`. Raw CSVs: `bench/phase0/results/` (gitignored).

## Headline (median of 3 sessions, 1e7 rows, ms; lower is better)

| Kernel | Voo native (best variant) | Voo wasm (same variant, scalar build) | DuckDB 1 thread | Polars 1 thread | DuckDB 24 threads | Polars 24 threads | std sort_unstable (native / wasm) |
|---|---|---|---|---|---|---|---|
| sort u64 random | 162.6 (radix11-prealloc) | 157.5 | 663.1 | 144.7 | 111.7 | 50.8 | 136.9 / 246.0 |
| group-by sum, 100 groups | 9.0 (hashagg) | 13.8 | 35.7 | 43.3 | 8.0 | 17.5 | - |
| group-by sum, 1M groups | 148.2 (hashagg-prealloc) | 173.7 | 292.4 | 691.9 | 81.4 | 117.6 | - |
| corr f64, shift 1e9 | 15.2 (comoment-chunked) | 15.9 | 54.5 | 11.0 | 7.7 | 11.4 | - |

## What this says
- Sort (native): best Voo radix (11-bit, 6 passes, 162.6 ms) takes 1.19x the time of Rust `sort_unstable` (136.9 ms), so the plan gate (ratio at most 1.0 vs ipnsort) is not met. Single-thread Polars is 144.7 ms.
- Sort (wasm): the same radix takes 157.5 ms, which is 1.56x faster than wasm `sort_unstable` (246.0 ms). Wasm `sort_unstable` is 1.80x slower than native, but wasm radix is within 0.97x of native radix.
- Group-by: vs single-thread DuckDB the kernel is 3.98x (100 groups) and 1.97x (1M groups) faster; vs single-thread Polars 4.83x and 4.67x faster. Against 24-thread DuckDB it is 1.13x and 1.82x slower, because the kernel is single-threaded.
- Correlation: the chunked co-moment (15.2 ms) is 2.64x faster than Welford (40.0 ms), 3.60x faster than single-thread DuckDB, and 1.38x the time of single-thread Polars (11.0 ms). Its accuracy is better than both (see below).
- Wasm vs native (same source, scalar build): wasm took 0.75x to 1.80x the native time across 12 variant pairs (table below; slowest pair: sort_random_u64 - std-sort_unstable). First measurement of the gap the plan marks UNVERIFIED.

## Wasm vs native, per pair (median ms)

| Kernel / param | Variant | Native | Wasm | Wasm / native |
|---|---|---|---|---|
| corr_f64 shift=0e0 | voo-comoment-chunked | 15.15 | 15.49 | 1.02x |
| corr_f64 shift=0e0 | voo-welford | 40.93 | 49.71 | 1.21x |
| corr_f64 shift=1e9 | voo-comoment-chunked | 15.15 | 15.90 | 1.05x |
| corr_f64 shift=1e9 | voo-welford | 39.98 | 50.09 | 1.25x |
| groupby_sum 100 | voo-hashagg | 8.96 | 13.77 | 1.54x |
| groupby_sum 100 | voo-hashagg-prealloc | 10.58 | 14.56 | 1.38x |
| groupby_sum 1000000 | voo-hashagg | 220.99 | 166.52 | 0.75x |
| groupby_sum 1000000 | voo-hashagg-prealloc | 148.19 | 173.74 | 1.17x |
| sort_random_u64 - | std-sort_unstable | 136.93 | 246.01 | 1.80x |
| sort_random_u64 - | voo-radix | 285.00 | 230.23 | 0.81x |
| sort_random_u64 - | voo-radix-prealloc | 216.07 | 189.27 | 0.88x |
| sort_random_u64 - | voo-radix11-prealloc | 162.58 | 157.47 | 0.97x |

## Sort variants (median of 3 sessions, 1e7 random u64, ms)

| Variant | Native | vs native `sort_unstable` | Wasm | vs wasm `sort_unstable` |
|---|---|---|---|---|
| std `sort_unstable` | 136.9 | 1.00x | 246.0 | 1.00x |
| Voo radix 8-bit, 8 passes, prealloc | 216.1 | 1.58x | 189.3 | 0.77x |
| Voo radix 11-bit, 6 passes, one histogram pass, prealloc | 162.6 | 1.19x | 157.5 | 0.64x |

Native spread across sessions: 11-bit 16.3%, 8-bit prealloc 40.0%, so the native 11-bit vs 8-bit gap (1.33x) is only partly above noise. Unit-tested against `sort_unstable`. Only u64 random keys were measured; the plan's sorted, few-unique and skewed distributions are untested.

## Correlation accuracy (shifted by 1e9, n=2e6, abs error in corr vs numpy on mean-shifted data)

| Implementation | abs error in corr |
|---|---|
| Voo Welford (per-element update) | 3.1e-8 |
| DuckDB 2.0.1 | 1.2e-8 |
| Polars 2.2.0 | 4.3e-10 |
| Voo chunked co-moment (4096-row chunks, first-element-shifted, Chan pairwise merge, means kept as offsets) | 3.4e-15 |

The first chunked version stored chunk means as absolute values near 1e9 and reached only 5.9e-10 on corr and missed the 1e-9 variance tolerance; keeping means as offsets from the first element removed that error. The chunked kernel meets the plan's accuracy gate (no worse than the baselines) on this input. One data distribution and one shift were tested; other distributions are untested.

## Phase 0 exit criterion status
- Met: all 3 kernels on native and wasm32 vs DuckDB and Polars, one script (`reproduce.sh`) reproduces the numbers, correctness cross-checked.
- Not met: 3 separate Colab sessions (done as 3 back-to-back local runs instead), and the native sort gate fails (best radix variant is 1.19x the time of `sort_unstable`; in wasm it is 0.64x). The correlation accuracy gate is met by the chunked kernel.

## Sort follow-up 2: digit width (native only, core 4, n=1e7 random u64, 5 repeats of best-of-5)

| Variant | Median ms | Range ms | vs `sort_unstable` |
|---|---|---|---|
| std `sort_unstable` | 144.3 | 136.5 to 148.3 | 1.00x |
| Voo radix 8-bit (prealloc) | 220.8 | 191.0 to 251.6 | 1.53x |
| Voo radix 10-bit | 184.3 | 182.1 to 190.6 | 1.28x |
| Voo radix 11-bit | 167.3 | 165.1 to 214.0 | 1.16x |
| Voo radix 12-bit | 215.1 | 206.2 to 227.7 | 1.49x |
| Voo radix 13-bit | 241.9 | 238.9 to 245.1 | 1.68x |
| Voo radix 16-bit | 282.1 | 276.2 to 301.6 | 1.95x |

Wider digits did not help: 11-bit is the fastest radix variant, and 12, 13 and 16-bit are progressively slower, so the native sort gate (ratio at most 1.0) still fails (best 11-bit: 1.16x). All widths are unit-tested against `sort_unstable` (`radix_bits_matches_std_for_all_widths`). The 11-bit variant had one slow repeat (214 ms), so its median is more reliable than its mean. These runs are separate from `results/` and were not added to the headline table; the variants will appear in `results/` the next time `reproduce.sh` runs. Untested: SIMD or software-write-combining scatter, parallel sort, and sorting (key, payload) pairs.

## Caveats (read before quoting any number)
- Correctness vs baselines: `crosscheck.py` (n=2e6, identical inputs dumped by the Voo binary) shows sort first/mid/last, group count, group total and row count match DuckDB 2.0.1 and Polars 2.2.0. The timing runs still use different generators per side, so only this cross-check ties them together.
- Voo kernels are simplified: sum only, u32 keys, no nulls, no strings, no multi-key sort. DuckDB and Polars do more work per row (nulls, result materialisation to Arrow).
- Thread counts differ: Voo is single-threaded, so the 1-thread columns are the fair comparison; the 24-thread columns show what a parallel Voo would have to beat.
- The `+simd128` wasm build is the same source with a target feature; no kernel uses explicit SIMD, so it shows no benefit and its label means only "built with the flag".
- Unexplained: native radix 285 ms vs prealloc 216 ms vs wasm 230 ms; group-by 1M native 221 ms vs prealloc 148 ms vs wasm 167 ms. Cause not confirmed (suspect allocation and page-fault cost; THP is `madvise`).
- Machine: 24-core i9-13900HX laptop, Firefox open during runs, no readable CPU governor, 3 sessions run back-to-back within a few minutes, not separate days. The plan called for 3 Colab sessions; this was one local machine. Spread (max-min over median) across the 3 sessions: median 5.6%, max 58.7%; 24 of 44 multi-session rows are at or under 7% and 7 exceed 15%. Treat differences under about 10% as noise.

## Environment
```
date: 2026-12-31T03:03:02Z
CPU(s):                                  24
Model name:                              13th Gen Intel(R) Core(TM) i9-13900HX
rustc 1.101.0 (4fe83d837 2026-12-22)
wasmtime 52.0.1
duckdb 2.0.1 polars 2.2.0
thp: always [madvise] never
governor: cat: /sys/devices/system/cpu/cpu4/cpufreq/scaling_governor: No such file or directory (os error 2)
single-thread runs pinned to core 4; uptime:  05:03:02 up 19:48,  1 user,  load average: 0.51, 0.70, 0.80
```

## Full summary
```
kernel          param   impl                                     median     min     max  spread%  n
corr_f64        shift=0e0 native-voo-comoment-chunked                 15.15   13.71   15.22    10.0  3
corr_f64        shift=0e0 wasm32-voo-comoment-chunked                 15.49   14.96   17.03    13.4  3
corr_f64        shift=0e0 wasm32-voo-comoment-chunked+simd128         16.46   15.13   17.03    11.5  3
corr_f64        shift=0e0 native-voo-welford                          40.93   40.25   41.66     3.4  3
corr_f64        shift=0e0 wasm32-voo-welford+simd128                  49.53   49.20   50.77     3.2  3
corr_f64        shift=0e0 wasm32-voo-welford                          49.71   49.20   49.79     1.2  3

corr_f64        shift=1e9 duckdb-2.0.1-threads=24(all)                 7.66    7.66    7.66     0.0  1
corr_f64        shift=1e9 polars-2.2.0-threads=1                      11.00   10.35   11.07     6.5  3
corr_f64        shift=1e9 polars-2.2.0-threads=24(all)                11.39   11.39   11.39     0.0  1
corr_f64        shift=1e9 native-voo-comoment-chunked                 15.15   14.49   15.27     5.1  3
corr_f64        shift=1e9 wasm32-voo-comoment-chunked                 15.90   15.64   17.34    10.7  3
corr_f64        shift=1e9 wasm32-voo-comoment-chunked+simd128         16.35   15.12   16.49     8.4  3
corr_f64        shift=1e9 native-voo-welford                          39.98   39.72   41.24     3.8  3
corr_f64        shift=1e9 wasm32-voo-welford                          50.09   49.31   50.81     3.0  3
corr_f64        shift=1e9 wasm32-voo-welford+simd128                  51.44   49.86   52.11     4.4  3
corr_f64        shift=1e9 duckdb-2.0.1-threads=1                      54.55   54.26   56.74     4.5  3

groupby_sum     100     duckdb-2.0.1-threads=24(all)                 7.95    7.95    7.95     0.0  1
groupby_sum     100     native-voo-hashagg                           8.96    8.88    9.39     5.7  3
groupby_sum     100     native-voo-hashagg-prealloc                 10.58   10.47   12.14    15.8  3
groupby_sum     100     wasm32-voo-hashagg                          13.77   13.31   16.67    24.4  3
groupby_sum     100     wasm32-voo-hashagg+simd128                  14.16   13.94   14.36     3.0  3
groupby_sum     100     wasm32-voo-hashagg-prealloc                 14.56   14.46   15.75     8.9  3
groupby_sum     100     wasm32-voo-hashagg-prealloc+simd128         15.50   14.65   18.37    24.0  3
groupby_sum     100     polars-2.2.0-threads=24(all)                17.48   17.48   17.48     0.0  1
groupby_sum     100     duckdb-2.0.1-threads=1                      35.67   35.66   41.98    17.7  3
groupby_sum     100     polars-2.2.0-threads=1                      43.32   41.98   43.81     4.2  3

groupby_sum     1000000 duckdb-2.0.1-threads=24(all)                81.43   81.43   81.43     0.0  1
groupby_sum     1000000 polars-2.2.0-threads=24(all)               117.59  117.59  117.59     0.0  1
groupby_sum     1000000 native-voo-hashagg-prealloc                148.19  146.87  155.09     5.5  3
groupby_sum     1000000 wasm32-voo-hashagg                         166.52  160.44  172.86     7.5  3
groupby_sum     1000000 wasm32-voo-hashagg+simd128                 168.94  157.90  177.42    11.6  3
groupby_sum     1000000 wasm32-voo-hashagg-prealloc                173.74  169.05  178.85     5.6  3
groupby_sum     1000000 wasm32-voo-hashagg-prealloc+simd128        179.00  176.17  185.88     5.4  3
groupby_sum     1000000 native-voo-hashagg                         220.99  219.22  222.02     1.3  3
groupby_sum     1000000 duckdb-2.0.1-threads=1                     292.45  291.56  302.75     3.8  3
groupby_sum     1000000 polars-2.2.0-threads=1                     691.91  687.44  737.51     7.2  3

sort_random_u64 -       polars-2.2.0-threads=24(all)                50.80   50.80   50.80     0.0  1
sort_random_u64 -       duckdb-2.0.1-threads=24(all)               111.74  111.74  111.74     0.0  1
sort_random_u64 -       native-std-sort_unstable                   136.93  134.04  137.32     2.4  3
sort_random_u64 -       polars-2.2.0-threads=1                     144.71  144.58  150.58     4.1  3
sort_random_u64 -       wasm32-voo-radix11-prealloc                157.47  157.42  163.21     3.7  3
sort_random_u64 -       wasm32-voo-radix11-prealloc+simd128        159.71  157.93  173.66     9.8  3
sort_random_u64 -       native-voo-radix11-prealloc                162.58  160.77  187.35    16.3  3
sort_random_u64 -       wasm32-voo-radix-prealloc                  189.27  183.26  200.88     9.3  3
sort_random_u64 -       wasm32-voo-radix-prealloc+simd128          189.28  174.25  285.39    58.7  3
sort_random_u64 -       wasm32-voo-radix+simd128                   198.16  180.27  209.18    14.6  3
sort_random_u64 -       native-voo-radix-prealloc                  216.07  175.28  261.75    40.0  3
sort_random_u64 -       wasm32-voo-radix                           230.23  227.69  251.16    10.2  3
sort_random_u64 -       wasm32-std-sort_unstable+simd128           244.69  244.60  247.19     1.1  3
sort_random_u64 -       wasm32-std-sort_unstable                   246.01  244.24  247.26     1.2  3
sort_random_u64 -       native-voo-radix                           285.00  283.05  296.35     4.7  3
sort_random_u64 -       duckdb-2.0.1-threads=1                     663.07  658.96  682.24     3.5  3

```
