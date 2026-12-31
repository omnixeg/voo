# Columnar memory and file formats

*Researched 2026-12-30. "Vendor" means published by the project itself.*

## 1. Key findings

- **Arrow is the in-memory standard.** The columnar spec (v1.5, in the Arrow 27.0.0 docs) gives O(1) random access, SIMD-friendly buffers and relocatable data with no pointer swizzling, so shared-memory access is zero-copy. It recommends 64-byte alignment and padding to match AVX-512 registers. Newer layouts include Binary/Utf8 View, List View and Run-End Encoded (random access O(log n)). Mutation is deliberately more expensive.
- **The Arrow C Data Interface** is zero-copy by design: no Flatbuffers dependency, a minimal C definition that can be copied into any codebase, and lifetime managed by a release callback. It is the cheapest cross-language FFI path found.
- **Parquet** is the interchange file standard: dictionary, RLE/bit-packing, DELTA_BINARY_PACKED, BYTE_STREAM_SPLIT, and an ALP float encoding (listed 2026). By my reading of the implementation-status table, only 3 of 11 listed implementations support ALP.
- **ORC** has stripes, per-stripe statistics, a row index per 10,000 rows, RLE v2 and optional ZLIB/Snappy/LZO/LZ4/ZSTD. I found no evidence that it leads on any axis.
- **Vortex** models an array as a tree of encodings with one canonical encoding per logical type. It cascades FastLanes, FSST and ALP, can compute on compressed data, and uses FlatBuffer metadata for O(1) column access. It is zero-copy compatible with Arrow. The README calls the file format stable since 0.36.0 but warns that library APIs may change.
- **Lance** has no row groups and alternates between two structural encodings by data width. It targets NVMe and object-store random access.
- **Shared research lineage:** FastLanes (1024-value vectors, scalar code that auto-vectorizes), FSST, ALP and BtrBlocks, per the Vortex README.
- **Configuration matters.** The Lance paper reports that Parquet, configured correctly, gets over 60x better random access than its defaults, so part of the "format gap" is tuning.

## 2. Numbers

| Item | Value | Source, date |
|---|---|---|
| Latest versions | Arrow 27.0.0 (2026-12-21); arrow-rs 60.3.0 (2026-12-26); Parquet format 2.14.0 (2026-09-11); Lance 15.0.0 (2026-11-30); Vortex 0.99.0 (2026-12-23); ORC 2.3.1 (2026-07-16) | GitHub releases and crates.io APIs, read 2026-12-30 |
| Write throughput | Vortex 1953 MB/s; Parquet 1029 MB/s; Lance 635 MB/s (re-verified 2026-12-31) | bench.vortex.dev (vendor), 2026-12-30 |
| Scan throughput | Vortex 14.50 GB/s; Parquet 3.65 GB/s; Lance 3.20 GB/s. Headline geomean ratios to Parquet: Vortex 6.40x, Lance 1.46x. (Re-verified 2026-12-31; the live page drifts.) | same. The page mixes aggregate throughput and geomean ratios, so they don't map one-to-one. |
| Total size, benchmark set | vortex-compact 1,512 MB; vortex 1,866 MB; Parquet zstd 2,075 MB; Parquet snappy 2,978 MB; Lance 3,727 MB; Arrow IPC 14,619 MB | same |
| Random access | Vortex 1.22 ms; Parquet 46.96 ms; Lance 2.00 ms; Arrow 3.64 ms | vortex.dev (vendor), 2026-12-30. Column mapping inferred from the stated 38x and 64%. |
| ClickBench | Vortex 38.29 ms; Parquet 60.00 ms; Lance 558.37 ms | vortex.dev (vendor), 2026-12-30 |
| README claims | Vortex: 100x random access, 10-20x scans, 5x writes. Lance: 100x random access vs Parquet. | READMEs (vendor), 2026-12-30. They conflict with the site's 6.4x scan and 2.5x write, and the site's own Lance vs Parquet random-access gap is about 23x, so treat as best case. |
| Tuned Parquet random access | over 60x better than default | arXiv 2504.15247, 2025-04-21 |
| FastLanes decode speed | over 40 values per CPU cycle on scalar code | PVLDB vol. 16 paper (year not in fetched text) |
| Hardware, dataset and configuration behind the Vortex benchmarks | UNVERIFIED | not stated in what I fetched |
| Independent reproduction of any figure above | UNVERIFIED | none found |

## 3. Implications for Voo

1. **Native layout is Arrow-compatible:** validity bitmap, fixed-width value buffers, offsets or views for strings, 64-byte aligned and padded. Pointer-free buffers also suit WASM linear memory and shared memory.
2. **Expose the Arrow C Data Interface** as the FFI boundary. It is the main route to interoperability at zero copy.
3. **Make encoding part of the column type:** canonical (Arrow layout) or an encoded tree (dictionary, run-end, bit-packed, frame-of-reference). Kernels run on encoded data directly, with canonical form as the single fallback. This avoids an explosion of encoding combinations (Vortex's rationale).
4. **Process in fixed 1024-value vectors with scalar loops that auto-vectorize.** FastLanes shows this decodes fast without platform-specific intrinsics, which matters across desktop, browser and embedded targets.
5. **Use string views in memory and FSST-style compression at rest.**
6. **Don't invent a file format.** Read and write Parquet for compatibility and evaluate Vortex as the native at-rest format.
7. **Calibrate the 100x goal.** Vendor numbers show roughly 1.5x to 6x on scans and queries versus Parquet; only random access reaches 20x to 40x. Layout alone will not deliver 100x, so the gain has to come from compressed-domain execution and the compiler.

## 4. Recommendation

Adopt the **Arrow v1.5 columnar buffer layout, 64-byte aligned, as Voo's canonical in-memory representation**. Add Vortex-style encoded arrays as an optional layer on top, never as the default. Persist to Parquet for exchange and, subject to benchmarking, to Vortex natively.

**Main tradeoff:** Voo gives up layout freedom (custom null representation, tighter packing, cheap in-place mutation) and accepts padding overhead. In return it gets zero-copy interop with the whole Arrow ecosystem.

## 5. Open questions

- Do the vendor benchmarks reproduce on Voo's workloads (sort, correlation, aggregation) on the 2-CPU Colab?
- Can Vortex, or a subset, compile to WASM and fit embedded footprints? UNVERIFIED: not checked.
- Is a pre-1.0 Vortex (0.99.0) an acceptable dependency, given the API-stability warning?
- How widely are view types and run-end encoding implemented across Arrow libraries?
- What is the mutation and append model on an immutable-leaning layout?
- How do Parquet encryption and post-quantum cryptography interact? Not researched.

## 6. Sources

- https://api.github.com/repos/apache/arrow/releases/latest
- https://api.github.com/repos/apache/parquet-format/releases/latest
- https://api.github.com/repos/lancedb/lance/releases/latest
- https://api.github.com/repos/vortex-data/vortex/releases/latest
- https://api.github.com/repos/apache/orc/releases/latest
- https://crates.io/api/v1/crates/arrow
- https://crates.io/api/v1/crates/parquet
- https://crates.io/api/v1/crates/lance
- https://crates.io/api/v1/crates/vortex
- https://arrow.apache.org/docs/format/Columnar.html
- https://arrow.apache.org/docs/format/CDataInterface.html
- https://parquet.apache.org/docs/file-format/data-pages/encodings/
- https://parquet.apache.org/docs/file-format/implementationstatus/
- https://orc.apache.org/specification/ORCv1/
- https://api.github.com/repos/apache/orc/readme
- https://api.github.com/repos/vortex-data/vortex/readme
- https://api.github.com/repos/lancedb/lance/readme
- https://vortex.dev/
- https://docs.vortex.dev/
- https://docs.vortex.dev/concepts/arrays
- https://bench.vortex.dev/
- https://lance.org/format/file/
- https://lance.org/format/file/encoding/
- https://arxiv.org/abs/2504.15247
- https://www.vldb.org/pvldb/vol16/p2132-afroozeh.pdf
