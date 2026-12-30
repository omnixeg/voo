# 07 GPU and accelerators

Research date: 2026-12-30. Vendor-run numbers are labelled as such.

## 1. Key findings

- **GPU data engines exist but are NVIDIA-only.** cuDF is the base library; cudf.pandas, a Polars GPU engine and the Sirius SQL engine for DuckDB all sit on it. Sirius requires Linux and an NVIDIA Turing-or-newer GPU. The Polars engine requires Volta-or-newer and Linux or WSL2.
- **They are still maturing.** The Polars GPU engine is "Open Beta". Unsupported operations fall back to the CPU, which costs a GPU-to-CPU copy. Sirius also falls back, and its docs list missing window functions, ASOF join and nested types.
- **GPUs win on large, compute-heavy work.** Polars says grouped aggregations and joins benefit most, and I/O-bound queries run about the same on GPU and CPU. The cuDF FAQ says small data can be slower on GPU because of transfers.
- **Portable options are weaker for data work.** WebGPU has a compute pipeline and is a W3C Candidate Recommendation Draft, but browser support is partial. wgpu (Rust) maps one WebGPU-style API onto Vulkan, Metal, D3D12 and OpenGL. I found no data-engine benchmarks on wgpu, Metal or Vulkan compute (UNVERIFIED).
- **The 150x headline is against pandas.** pandas is the slow baseline (94x behind the best CPU engine in my file 01), so it says little about Polars or DuckDB.

## 2. Numbers

| Item | Value | Source, date |
|---|---|---|
| cuDF release | 26.12.0 (uploaded 2026-12-10) | PyPI JSON, fetched 2026-12-30 |
| cuDF-Polars | 26.12.0, needs Python >=3.12 | PyPI JSON, 2026-12-10 |
| wgpu | v31.0.1 | GitHub releases feed, 2026-12-05 |
| WebGPU spec | Candidate Recommendation Draft, 16 Nov 2026 | W3C, 2026-11-16 |
| cudf.pandas vs pandas 2.2 | up to 150x, DuckDB-style join/groupby benchmark, 5 GB (vendor-run). GPU model not captured (UNVERIFIED) | NVIDIA blog, 2024-03-18 |
| cudf.pandas break-even | "very rough" rule: more than 10,000-100,000 rows | cuDF FAQ (current main) |
| Polars GPU tests passed | 99.2% with fallback, 88.8% without | Polars docs, undated |
| Polars GPU capacity | "1 TiB" raw data fits an 80 GiB GPU, workflow-dependent (vendor claim) | Polars docs, undated |
| PCIe 4.0 / 5.0 x16 | 31.5 / 63 GB/s per direction | Wikipedia PCI Express |
| PCIe 7.0 x16 | up to 242 GB/s per direction; spec final 2025-06-11 | Wikipedia PCI Express |
| NVLink-C2C (GH200) | 900 GB/s coherent, "7X faster than PCIe Gen5" (vendor) | NVIDIA, undated |
| Sirius vs DuckDB, TPC-H | chart only, no figures in text. UNVERIFIED | Sirius README |

PCIe values are spec figures, not measured throughput.

**WebGPU in browsers** (MDN compat data): Chrome 113 (partial; ChromeOS, macOS, Windows), Chrome 144 (adds Linux, Intel Gen12+ only), Firefox 141 (partial), Safari 26, Firefox Android not supported. MDN marks it "not Baseline".

**Vulkan and Metal.** Vulkan 1.4 is current and a "Roadmap 2026" milestone is announced. KosmicKrisp is a Mesa Vulkan 1.4 driver for Apple silicon. Metal is Apple-only. I found no Metal or Vulkan data-processing numbers (UNVERIFIED).

## 3. Implications for Voo

- **Transfer cost decides placement.** A column that crosses PCIe pays off only if it is reused or the work is heavy. A single sort or sum over CPU-resident data rarely covers the copy (my inference; not benchmarked).
- **Keep data on the device.** Fall back per operator with a visible diagnostic. Silent fallback hides copy costs, and agents need that signal.
- **Keep the logical plan device-independent.** Use Arrow-compatible column layouts, which cuDF and Polars already share, so Voo can exchange buffers with cuDF without conversion.
- **Make placement inspectable.** An `explain` that reports CPU, GPU or fallback per operator, plus a row-count threshold, serves the agent-first goal.
- **Do not require a GPU.** The target list includes browser, edge and embedded, where GPU compute is partial or missing.
- **Benchmarking needs a GPU.** The Colab session in the brief is CPU-only, so any GPU claim needs a GPU runtime first.

## 4. Recommendation

**Ship v1 CPU-only. Define device-agnostic operator interfaces now, and add one optional GPU backend through wgpu (WGSL compute), gated on a measured spike.** The spike runs sort and group-by on a Colab GPU against the CPU path. Do not depend on CUDA or cuDF. NVIDIA users can still reach cuDF through Arrow buffer exchange.

**Main tradeoff:** wgpu gives one codebase over Vulkan, Metal, D3D12 and WebGPU, but it will not match the mature NVIDIA-specific kernels in cuDF. I could not verify its compute throughput.

## 5. Open questions

- How fast are wgpu compute sort and hash group-by against cuDF and Polars on the same GPU? (UNVERIFIED)
- At what data size and operator mix does a GPU beat a tuned multi-core CPU, including the host-to-device copy?
- Does Apple's unified memory remove the copy cost for Metal? The Metal page did not say.
- Which operators (string, nested, window) can a GPU path skip in v1?
- How are floating-point sums made deterministic across vendors?

## 6. Sources

- https://github.com/rapidsai/cudf/releases.atom
- https://pypi.org/pypi/cudf-cu12/json
- https://pypi.org/pypi/cudf-polars-cu12/json
- https://github.com/rapidsai/cudf
- https://raw.githubusercontent.com/rapidsai/cudf/main/docs/cudf/source/cudf_pandas/faq.md
- https://docs.pola.rs/user-guide/gpu-support/
- https://developer.nvidia.com/blog/rapids-cudf-accelerates-pandas-nearly-150x-with-zero-code-changes/
- https://github.com/sirius-db/sirius
- https://www.w3.org/TR/webgpu/
- https://developer.mozilla.org/en-US/docs/Web/API/WebGPU_API
- https://raw.githubusercontent.com/mdn/browser-compat-data/main/api/GPU.json
- https://github.com/gfx-rs/wgpu
- https://github.com/gfx-rs/wgpu/releases.atom
- https://www.vulkan.org/
- https://developer.apple.com/metal/
- https://en.wikipedia.org/wiki/PCI_Express
- https://www.nvidia.com/en-us/data-center/grace-hopper-superchip/
