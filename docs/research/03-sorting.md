# 03 - Sorting algorithms (research, 2026-12-30)

## 1. Key findings

- **Fixed-width primitive keys on CPU:** SIMD quicksort (vqsort, in Google Highway) is the fastest published approach. Its authors claim "up to 20 times" the standard-library sorts. These are vendor claims, measured mostly on one Skylake-X Xeon.
- **Independent view:** An analysis by the author of ipnsort (bias disclosed) found vqsort fastest from about 50k elements. ipnsort, a generic scalar pdqsort derivative, catches Intel's AVX-512 sort at about 1M elements.
- **Robustness matters more than peak speed.** Intel's x86-simd-sort degrades badly with many equal keys. vqsort and x86-simd-sort do not exploit already-sorted input, while pdqsort-derived sorts handle it in O(N).
- **IPS4o** (in-place parallel samplesort) is the strongest published robust parallel comparison sort. Its in-place radix variant wins mainly for small keys, near-uniform data, or sequential runs. The authors advise comparison sorts for robust general use because integer sorters showed "major performance problems".
- **GPU:** Radix sort is the standard approach (Onesweep, hybrid radix). Results are memory-bandwidth-bound.
- **Strings and multi-key:** The literature points to string sample sort, multikey quicksort and LCP merge. I could not verify any numbers for these.
- **No evidence** supports a 100x gain over the best existing sorts on comparable hardware.

## 2. Numbers

| Claim | Source, date |
|---|---|
| VQSort about 10x LLVM `std::sort` on large arrays; pdqsort about 2x `std::sort` | Highway sort README, "as of 2022-06-07" and "2023-06" |
| 1M f32 keys, 1 thread, Xeon 6154 at 3 GHz, AVX-512: std 54 MB/s vs vq 1143 MB/s | Same README (undated example) |
| 10K u64 keys: 2.3x vs `std::sort`; shrinks to 1.4x once AVX-512 throttling of following code is counted | Same README |
| VQSort vs x86-simd-sort, 10 to 100K keys: geomean 1.48 (32-bit), 1.44 (64-bit). Vs vxsort: 1.41 (32-bit), 1.20 (64-bit) | Same README, competitors imported 2023-06-06 |
| vqsort integrated into ips4o: geomean speedup 1.59; up to 20x standard-library sorts | arXiv 2205.05982, 2022-05-12 (abstract only) |
| IPS4o: almost 3x the best in-place parallel competitor; 21 codes, 6 types, 10 distributions, 4 machines | arXiv 2009.13569, 2020-09-28 (abstract) |
| IPS4o sequential: up to 1.5x BlockQuicksort | arXiv 1705.02257, 2017 (abstract) |
| x86-simd-sort: up to 3x with OpenMP (max 16 threads); `object_qsort` up to 5x (32-bit) and 4x (64-bit) | x86-simd-sort README (undated; release v8.0 published 2026-12-03 per GitHub API) |
| x86-simd-sort on 5% common-value input: vqsort about 14x faster (Windows) and about 26x (Linux) at 10M | Voultapher AVX-512 analysis (undated) |
| Ascending input at 100K: ipnsort about 20x faster than the two SIMD sorts (Windows), about 15x (Linux) | Same analysis |
| GPU: Onesweep 29.4 GKey/s on 256M random 32-bit keys (A100), about 1.5x CUB | arXiv 2206.01784, 2022-06-03 |
| GPU: 2 GB of 8-byte records in about 50 ms, 2.32x prior GPU radix. Heterogeneous 64 GB: 2.06x (skewed) and 1.53x (uniform) vs a 16-thread CPU radix sort | arXiv 1611.01137, 2016-11-03 |
| Latest releases: Highway 1.4.0 (2026-04-23); x86-simd-sort v8.0 (2026-12-03) | GitHub releases API |

**UNVERIFIED / not found:**
- AVX2, NEON and WASM-SIMD throughput for vqsort
- Any string-sort or multi-key numbers
- Same-hardware CPU-vs-GPU comparisons
- Results on post-2023 CPUs
- Paper body tables (I read abstracts only)
- The Highway README sort section was last committed 2023-06-26 (GitHub API), so its numbers have not been refreshed.

## 3. Implications for Voo

- Treat the baseline as a robust pdqsort/ipnsort-class sort. Beating `std::sort` by about 10x on primitives is plausible, but 100x is not supported by any source.
- Large arrays are memory-bandwidth-bound, so gains over the best SIMD sorts are limited to tens of percent. Multithreading and the data layout matter more there.
- Specialise by key type at compile time. Primitive keys get SIMD sorting networks and SIMD partition; other types get a scalar fallback.
- Include pattern defeating: run detection, equal-key filtering, and a worst-case guard. Both SIMD sorts lacking these is the main cautionary result.
- Portability is a design constraint. Voo targets WASM, whose SIMD is 128-bit only (my inference, not a fetched source). AVX-512 results do not transfer, and the AVX-512 startup/throttling caveats apply only on the old Intel CPUs the README discusses.
- Multi-key sorts should be compiled down to normalised fixed-width keys where possible. Variable-length strings need a separate path, such as multikey quicksort or string sample sort.
- Benchmarks must be reported per distribution (random, sorted, few-unique, skewed) and per size, not as a single headline ratio.

## 4. Recommendation

Make the default sort a pdqsort-family core with run detection and a worst-case guard. Add a vqsort-style SIMD partition and sorting-network base case for primitive keys, written once against a portable vector abstraction. Make radix and GPU sorts opt-in paths for fixed-width keys.

**Main tradeoff:** Per-ISA engineering and testing cost, plus more code than a scalar-only sort, in exchange for the largest verified speedup on primitive keys. Radix is not the default because the IPS4o authors found integer sorters less robust across inputs.

## 5. Open questions

- What are the real vqsort and ipnsort numbers on AVX2, NEON and WASM SIMD128? We could measure them on the Colab session (2 CPUs only).
- How does a Rust-native SIMD partition compare with Highway through FFI?
- For string and multi-key sorting, which approach wins on real data? Numbers are needed.
- When is a counting or radix sort better than SIMD quicksort for 32-bit and 64-bit keys? Voultapher's analysis claims radix is "almost certainly faster" for keys of 16 bytes or less, but gives no numbers I could verify.
- Is a GPU path justified when transfer costs are included?

## 6. Sources

- https://raw.githubusercontent.com/google/highway/master/hwy/contrib/sort/README.md
- https://raw.githubusercontent.com/ips4o/ips4o/master/README.md
- https://raw.githubusercontent.com/intel/x86-simd-sort/main/README.md
- https://raw.githubusercontent.com/Voultapher/sort-research-rs/main/writeup/intel_avx512/text.md
- https://raw.githubusercontent.com/Voultapher/sort-research-rs/main/writeup/ipnsort_introduction/text.md
- https://raw.githubusercontent.com/Voultapher/sort-research-rs/main/writeup/driftsort_introduction/text.md
- https://arxiv.org/abs/2205.05982
- https://arxiv.org/abs/1705.02257
- https://arxiv.org/abs/2009.13569
- https://arxiv.org/abs/2106.05123
- https://arxiv.org/abs/2206.01784
- https://arxiv.org/abs/1611.01137
- https://arxiv.org/abs/1403.2056
- https://arxiv.org/abs/1305.1157
- http://export.arxiv.org/api/query?id_list=2206.01784,1611.01137,2009.13569
- https://api.github.com/repos/google/highway/releases/latest
- https://api.github.com/repos/intel/x86-simd-sort/releases/latest
- https://api.github.com/repos/google/highway/commits?path=hwy/contrib/sort/README.md&per_page=1
