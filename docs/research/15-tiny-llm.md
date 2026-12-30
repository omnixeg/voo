# 15. Tiny LLMs and on-device inference

Research date: 2026-12-30. Sources were fetched with curl on that date (WebSearch/WebFetch were not available). Model-card scores are vendor-reported.

## 1. Key findings

- **Small open-weight models are mainstream.** Examples: Qwen3-0.6B, Qwen3.5-0.8B (the model llama.cpp's own README uses in its quickstart), Gemma 4 E2B, Phi-4-mini and SmolLM3-3B; their cards list Apache-2.0 or MIT licenses.
- **GGUF is the practical local format.** The spec calls for single-file deployment, `mmap` compatibility and extensible key-value metadata. By downloads, the top GGUF repos are mostly 26-35B mixture-of-experts models and fine-tunes (30-repo sample), so "tiny" is a segment, not the centre.
- **Quantization is a tooling problem, not a research one.** `llama-quantize` offers k-quants, i-quants, importance matrices and an automatic `--target-bpw` mode. Quality is judged by perplexity or KL divergence; the README gives no quality figures.
- **Ternary models need their own kernels.** BitNet b1.58 is trained from scratch at ~1.58 bits. Its model card warns that the transformers path gives no speed or energy gain; only `bitnet.cpp` does.
- **Three runtimes matter.** llama.cpp (GGUF), ONNX Runtime GenAI (Python, C#, C/C++, Java; CPU, CUDA, DirectML, OpenVINO, QNN, WebGPU; constrained decoding, tool-call grammars) and ExecuTorch (phones to microcontrollers, link-only-what-you-use runtime).
- **WASI-NN is stalled.** Its WIT enumerates `ggml`, `onnx`, `pytorch` and other encodings, but it is Phase 2, the last push was 2024-10-28, and Phase 4 needs two independent implementations.
- **Small models are modest reasoners.** Gemma 4 E2B scores 60.0% on MMLU-Pro and 43.4% on GPQA Diamond. Use them for narrow, structured tasks.

## 2. Numbers

| Item | Value | Source / date |
|---|---|---|
| Llama-3.1-8B size, F32 to Q4_K_M | 32.1 GB to 4.9 GB | llama.cpp quantize README, fetched 2026-12-30 |
| Same model, bits/weight and size | Q4_K_M 4.89 bpw, 4.58 GiB; Q8_0 8.50 bpw, 7.95 GiB; F16 14.96 GiB; IQ1_S 2.00 bpw, 1.87 GiB | same |
| Same model, speed (prompt @512 / generation @128, t/s) | Q4_K_M 821.81 / 71.93; Q8_0 865.09 / 50.93; F16 923.49 / 29.17 | same; test hardware UNVERIFIED |
| bitnet.cpp vs full precision | 1.37-5.07x (ARM), 2.37-6.17x (x86); energy -55.4% to -70.0% (ARM), -71.9% to -82.2% (x86) | microsoft/BitNet README, fetched 2026-12-30; technical report dated 2024-10 |
| BitNet b1.58 2B4T | non-embedding memory 0.4 GB; CPU decode 29 ms/token; ARC-Challenge 49.91 | HF model card; model created 2025-04-15 |
| BitNet-embedding-0.6B / 270M | 1.42-2.28x / 1.32-1.74x faster prefill than F16 (8 threads, x86) | BitNet README, entry dated 2026-07-20 |
| Gemma 4 E2B | 2.3B effective (5.1B with embeddings), 128K context, native function calling, audio input; MMLU-Pro 60.0%, LiveCodeBench v6 44.0% | HF card; created 2026-03-02 |
| Qwen3-0.6B | 0.6B (0.44B non-embedding), 32,768 context | HF card; created 2025-04-27 |
| Phi-4-mini-instruct | 3,836,021,760 parameters, 128K context, MIT | HF API and card; created 2025-02-19 |
| Latest releases | llama.cpp v1.2.0 (2026-12-16); ONNX Runtime v1.32.0 (2026-11-13); ORT GenAI v0.20.0 (2026-11-14); ExecuTorch v1.7.0 (2026-12-29) | GitHub releases API |
| Runtime binary size, WASM or browser tokens/s, phone tokens/s | UNVERIFIED | not found |
| Whether wasmtime ships WASI-NN ggml support | UNVERIFIED | README path returned 404 |

## 3. Implications for Voo

1. **Do not write inference kernels.** The kernel work (k-quants, BitNet, NPU paths) lives in fast-moving projects. Voo's value is the typed boundary around them.
2. **Define a small `model` capability.** Operations: load, embed, classify, generate-with-schema. The ABI is C plus Arrow, consistent with doc 10; a WIT adapter can mirror WASI-NN's graph/tensor shape without depending on it.
3. **Make columns the unit of work.** Prefill ran about 10x faster than decode in the table above. This is an inference from one table, not a measurement of Voo. It suggests batched column operations (embed, classify, extract) are the efficient use. Return embeddings as Arrow fixed-size lists.
4. **Type the output.** Derive grammars or JSON schemas from Voo types and use constrained decoding where the runtime offers it (ORT GenAI lists it). Treat all model output as untrusted input and validate it.
5. **Pin models by content hash.** GGUF is a single file, and llama.cpp ships a GGUF hash tool. A Voo program should record the model digest alongside its results.
6. **Keep it out of core.** The runtime must be an opt-in module, so embedded and browser targets pay nothing, in line with doc 13.
7. **Never claim a 100x LLM speedup.** No evidence supports one; the BitNet gains above are against full-precision baselines and need purpose-trained models.

## 4. Recommendation

Make **GGUF served by llama.cpp the single first-class on-device backend**, behind the opt-in C-ABI/Arrow `model` capability. Ship ONNX Runtime GenAI later as a second backend, only where users need NPUs or Windows ML.

**Main tradeoff:** Voo depends on a fast-moving C++ project, and its NPU and browser story stays weaker than ORT GenAI's (llama.cpp NPU support is UNVERIFIED). The alternative, a native Rust engine, would cost far more engineering effort (my judgement, not measured).

## 5. Open questions

- What are real tokens/s and memory for Qwen3.5-0.8B and Gemma 4 E2B on the Colab 2-CPU runtime? Benchmark it; no published figure covers this setup.
- Can llama.cpp compile to WASM at an acceptable size and speed?
- Do WASI-NN or wasmtime offer a stable path for ggml, or must hosts bridge by hand?
- How much accuracy does Q4_K_M lose on small models (under 1B) for extraction tasks?
- Which Voo use cases truly need an LLM rather than rules or a small classifier?

## 6. Sources

- https://raw.githubusercontent.com/ggml-org/llama.cpp/master/README.md
- https://raw.githubusercontent.com/ggml-org/llama.cpp/master/tools/quantize/README.md
- https://raw.githubusercontent.com/ggml-org/ggml/master/docs/gguf.md
- https://raw.githubusercontent.com/microsoft/BitNet/main/README.md
- https://raw.githubusercontent.com/microsoft/onnxruntime-genai/main/README.md
- https://raw.githubusercontent.com/pytorch/executorch/main/README.md
- https://raw.githubusercontent.com/WebAssembly/wasi-nn/main/README.md
- https://raw.githubusercontent.com/WebAssembly/wasi-nn/main/wit/wasi-nn.wit
- https://api.github.com/repos/WebAssembly/wasi-nn
- https://api.github.com/repos/ggml-org/llama.cpp/releases/latest
- https://api.github.com/repos/microsoft/onnxruntime/releases/latest
- https://api.github.com/repos/microsoft/onnxruntime-genai/releases/latest
- https://api.github.com/repos/pytorch/executorch/releases/latest
- https://huggingface.co/microsoft/BitNet-b1.58-2B-4T/raw/main/README.md
- https://huggingface.co/google/gemma-4-E2B-it/raw/main/README.md
- https://huggingface.co/Qwen/Qwen3-0.6B/raw/main/README.md
- https://huggingface.co/microsoft/Phi-4-mini-instruct/raw/main/README.md
- https://huggingface.co/HuggingFaceTB/SmolLM3-3B/raw/main/README.md
- https://huggingface.co/api/models?filter=gguf&sort=downloads&direction=-1&limit=30
