# 23 - Numerics and data semantics

Research date: 2026-12-31. Note on method: the WebSearch tool failed (gateway error 500) and WebFetch was rejected (HTTP 429), so every source below was fetched with `curl` from a shell. No search-engine results were used. Anything not read in a fetched page is marked UNVERIFIED.

## 1. Key findings (state of the art)

- **Float determinism.** WebAssembly is deterministic except for a short list. The design doc says NaN bit patterns are nondeterministic when an operator returns NaN, and the sign bit of a NaN from non-NaN inputs is nondeterministic. The relaxed SIMD instructions have nondeterministic results. The relaxed-SIMD proposal states that the same instruction with the same inputs may return different results, and that splitting an app across runtimes can surprise it. Rust's `f64` docs mark several math functions as having non-deterministic precision that varies by platform and Rust version. They also expose `mul_add_relaxed`, `algebraic_*` ops and `total_cmp`.
- **Null vs NaN.** Polars treats `null` as the only missing marker and NaN as a valid float, distinct from null. pandas historically used NaN for NumPy dtypes, which forces data to float64 or object. It now also offers `pd.NA`, which propagates through arithmetic and comparisons, plus `NaT` for datetimes.
- **Decimals.** Arrow stores decimals as two's-complement integers with precision and scale, in 32, 64, 128 or 256-bit widths. The 32/64-bit widths came in schema version 1.5. `rust_decimal` uses a 96-bit integer, a scale and a sign bit, and preserves trailing zeros.
- **Time.** Arrow timestamps are int64 counts since the Unix epoch and exclude leap seconds. With a non-empty timezone the value is a UTC instant and the zone is display metadata. With an empty timezone it is a wall-clock value in an unknown zone, which must not be treated as UTC.
- **Strings and Unicode.** Unicode 18.0 was released 2026-09-16. Arrow has a Utf8View (variable-size binary view) layout alongside the classic one.
- **Categoricals.** pandas stores a categories array plus integer codes, and ordered categoricals sort by category order, not lexically. Polars separates Enum (fixed categories) from Categorical (dynamic encoding).

## 2. Numbers

| Item | Value | Source / date |
|---|---|---|
| Unicode 18.0 | 13,007 new characters, 172,808 total | unicode.org/versions/latest, release 2026-09-16 |
| IANA tzdb | 2026f; Cuba stays at -04 through 2027-11-07; no more leap seconds | tzdb NEWS, 2026-10-27 |
| Arrow latest release | 27.0.0 | arrow.apache.org/release, 2026-12-21 |
| Arrow decimal widths | 32, 64, 128, 256 bits | Schema.fbs (main), fetched 2026-12-31 |
| rust_decimal | 1.43.0; 96-bit integer + scale + sign | docs.rs, fetched 2026-12-31 |
| pandas | 3.1.2 | pandas whatsnew, 2026-11-30 |
| Rust std docs | 1.101.0 (2026-12-22) | doc.rust-lang.org, as displayed on the page |
| Max precision per decimal width | UNVERIFIED (not read in fetched text) | - |
| rust_decimal max scale | UNVERIFIED (an example uses scale 28; no limit was read) | - |
| Relaxed SIMD phase and engine support | UNVERIFIED (only poll headings seen) | - |
| Any speed or benchmark figure (decimal, tz conversion, UTF-8 validation, dictionary encoding) | UNVERIFIED, none gathered this session | - |

## 3. Implications for Voo

1. **Floats are strict by default.** Voo should not fuse multiply-add implicitly or reassociate reductions, and should not use relaxed SIMD in default mode. Opt-in fast modes (`relaxed`, `algebraic`) should be explicit and visible to tooling. This gives reproducible results across native and WASM backends and across runtimes.
2. **Canonicalize NaN at boundaries** (serialization, hashing, grouping, equality keys), since WASM leaves NaN bits unspecified. Provide a total order via the `total_cmp` approach for sorting and group-by.
3. **Null is not NaN.** Use a validity bitmap for nulls, as Arrow does, with NaN remaining an ordinary float. Propagate null through arithmetic and comparisons (three-valued logic). Reductions should skip nulls explicitly.
4. **Decimal is a first-class scaled-integer type** with 64 and 128-bit backing and explicit precision and scale. Overflow must be checked, never silent.
5. **Time model:** int64 UTC instants with a unit (s, ms, us, ns) and the zone held as metadata. Keep "local/naive" wall-clock time as a separate type that cannot silently convert. Ship a pinned tzdb version, since rules change (2026f changed Cuba) and a binary must say which one it used.
6. **Strings:** UTF-8 by default, validated at ingestion. Compare by bytes by default, and make Unicode normalization and collation explicit calls rather than implicit behavior.
7. **Categoricals** are a dictionary-encoded type with integer codes. Offer fixed (Enum-like) and dynamic variants, and keep ordering explicit.

## 4. Recommendation

Adopt Arrow-compatible physical semantics as Voo's data model (validity-bitmap nulls separate from NaN, UTC-instant timestamps, scaled-integer decimals, dictionary categoricals, UTF-8 strings), with strict deterministic float arithmetic as the default and relaxed math as an explicit opt-in. This gives zero-copy interop with the existing ecosystem and removes the largest sources of silent wrong answers.

**Main tradeoff:** strict determinism gives up the speed of fused and relaxed instructions on some targets, and bitmap null handling costs extra work compared with sentinel values. How large that cost is for Voo's workloads is UNVERIFIED and needs benchmarks.

## 5. Open questions

- How large is the speed cost of strict floats and of bitmap nulls on Voo's target workloads? The Colab 2-CPU runtime could measure this.
- Should the default decimal be 128-bit, with 64-bit as an optimization?
- Which tzdb version should be embedded, and how is it updated in browser and embedded builds?
- Should string comparison be bytewise only, or locale-aware by default?
- What is the current status and engine support of relaxed SIMD? It was not verified.

## 6. Sources (fetched with curl, 2026-12-31)

- https://raw.githubusercontent.com/WebAssembly/relaxed-simd/main/proposals/relaxed-simd/Overview.md
- https://raw.githubusercontent.com/WebAssembly/design/main/Nondeterminism.md
- https://www.unicode.org/versions/latest/ (redirected to Unicode 18.0.0)
- https://raw.githubusercontent.com/apache/arrow/main/format/Schema.fbs
- https://raw.githubusercontent.com/apache/arrow/main/docs/source/format/Columnar.rst
- https://arrow.apache.org/release/
- https://data.iana.org/time-zones/tzdb/NEWS
- https://www.rfc-editor.org/rfc/rfc9636.txt
- https://pandas.pydata.org/docs/user_guide/missing_data.html
- https://pandas.pydata.org/docs/user_guide/categorical.html
- https://pandas.pydata.org/docs/whatsnew/index.html
- https://docs.pola.rs/user-guide/expressions/missing-data/
- https://docs.pola.rs/user-guide/expressions/categorical-data-and-enums/
- https://docs.rs/rust_decimal/latest/rust_decimal/
- https://doc.rust-lang.org/std/primitive.f64.html
