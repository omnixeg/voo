# 10. Cross-language interoperability

Research date: 2026-12-30. All pages and release APIs were fetched on that date.

## 1. Key findings

- **The C ABI is the common floor.** cbindgen generates C/C++11 headers (also Cython) from Rust, standalone or from `build.rs`.
- **The Arrow C Data Interface is the data standard.** It is a tiny, ABI-stable set of C structs meant to be copied into a project with no Arrow dependency. It is zero-copy within one process and uses a producer-supplied `release` callback for lifetime. Cross-process sharing and persistence are explicit non-goals.
- **The Arrow C Stream Interface adds a blocking, pull-style iterator** (`get_schema`, `get_next`, `get_last_error`, `release`). A C Device interface exists for non-CPU buffers.
- **Python:** the Arrow PyCapsule protocol wraps these structs in named capsules (`arrow_schema`, `arrow_array`, `arrow_array_stream`) exposed via `__arrow_c_schema__`, `__arrow_c_array__` and `__arrow_c_stream__`. Libraries exchange data without PyArrow; a capsule is consumable once. PyO3 supports CPython 3.9+, PyPy 7.3 and GraalPy 25.4+, plus the `abi3` stable ABI and `abi3t` for Python 3.15+. Free-threaded builds have been supported since PyO3 0.23.
- **ADBC is a database API, not a general FFI.** It returns `ArrowArrayStream` results and has client libraries for C/C++, C#, Go, Java, JavaScript, Python, R, Ruby and Rust. It aims for ABI compatibility through a versioned driver function table (`AdbcDriverInitFunc`).
- **WIT/Component Model** is a language-agnostic IDL with records, variants, resources, lists, maps, streams and futures. WASI 0.3 adds `async func`, `stream<T>` and `future<T>`. Wasmtime 46+ enables it by default, and jco supports it. The docs list guest toolchains for C/C++, C#, Dart, Go, JavaScript, Python, Rust and MoonBit.
- **Generators:** UniFFI has full Kotlin, Swift and Python support and ships Ruby. C# and Go are third-party. It is Rust-library-centric, and its README says it is "a long way from a 1.0 release". I could not read the napi-rs docs; the napi.rs fetch returned only a redirect.

## 2. Numbers

| Item | Value | Source, date |
|---|---|---|
| Arrow release | 27.0.0 | GitHub releases API, 2026-12-21 |
| ADBC release | 25 | GitHub releases API, 2026-10-21 |
| Struct field counts | ArrowSchema 9 fields, ArrowArray 10, ArrowArrayStream 5 | Arrow docs v27.0.0 |
| PyO3 / cbindgen | 0.30.1 / 0.29.4 | GitHub, 2026-10-14 / 2026-06-10 |
| Wasmtime | 52.0.1 (the project has 47 installed) | GitHub, 2026-12-22 |
| napi-rs `napi` crate | 3.18.0 | GitHub, 2026-12-22 |
| UniFFI | v0.33.0 (latest tag) | GitHub tag commit, 2026-11-25 |
| WASI 0.3.0 / 0.3.1 | shipped 2026-06-11 / 2026-08-11 | wasi.dev roadmap |
| PostgreSQL binary format | 6 bytes of overhead per 4-byte int32 value (60%) | Arrow blog, 2025-02-28 |
| Row-protocol slowdown | Some systems took over 10 min for a ~10 s dataset (about 60x). | Arrow blog, 2025-02-28, citing a 2017 paper I did not fetch |
| ADBC vs ODBC (Snowflake, R) | About 57 min vs about 50 s on the largest set | ADBC issue #2508, filed 2025-02-10. This is a user report; the issue was closed 2025-09-16 and I did not verify the cause. |
| FFI call latency (PyO3, N-API, C) | UNVERIFIED | No figure found |
| Component Model call and copy cost | UNVERIFIED | No figure found |


## 3. Implications for Voo

1. Define a stable, versioned C ABI first. Generate headers from the Voo compiler, using cbindgen only for Rust-side runtime pieces.
2. Make the Arrow C Data and Stream structs the only data type crossing the boundary. Implement them natively, with no dependency on an Arrow library. Columnar data is Voo's core workload, so this costs almost nothing.
3. Expose `__arrow_c_stream__` on Voo's Python objects, and consume it on input. That makes Voo interoperable with every PyCapsule-aware library without PyO3 in the contract.
4. Generate WIT from Voo signatures for the WASM target. Treat WIT as a second, derived surface. Pointer sharing is an in-process idea, so I infer it will not carry across isolated wasm memories. That is not verified.
5. Use one interface description to emit the C header, the WIT file and thin wrappers for Python (PyO3/maturin) and Node (napi-rs). 
6. Defer ADBC until Voo has a database-like component. When it does, implement an ADBC driver rather than a custom client API.
7. Upgrade Wasmtime (47 installed, 52.0.1 current) and benchmark boundary costs on Colab ourselves. The 100x goal needs measured FFI overhead, and I found none.

## 4. Recommendation

Adopt **C ABI + Arrow C Data/Stream Interface as the canonical boundary**, and derive every other binding (PyCapsule, N-API, WIT, ADBC) from it. Main tradeoff: this type system is limited to Arrow types and a blocking pull model, and it gives no zero-copy across process or sandbox boundaries. Those cases will need serialization or copies, and they are the ones where WASI 0.3 async streams might later help.

## 5. Open questions

- What does moving Arrow buffers across a component boundary cost under WASI 0.3?
- Is WASI 0.3.2 released? The two official pages disagree.
- Which thread-safety rules apply when a free-threaded Python or Node thread releases Voo-owned memory? I found no spec text.
- What are napi-rs and N-API ABI-stability guarantees in practice? I did not read them.
- Is UniFFI usable beyond Rust, or does Voo need its own generator?

## 6. Sources (fetched 2026-12-30)

- https://arrow.apache.org/docs/format/CDataInterface.html
- https://arrow.apache.org/docs/format/CStreamInterface.html
- https://arrow.apache.org/docs/format/CDataInterface/PyCapsuleInterface.html
- https://arrow.apache.org/docs/format/CDeviceDataInterface.html
- https://arrow.apache.org/adbc/current/index.html
- https://arrow.apache.org/adbc/current/faq.html
- https://arrow.apache.org/adbc/current/format/versioning.html
- https://arrow.apache.org/adbc/current/format/specification.html
- https://arrow.apache.org/adbc/current/format/comparison.html , https://arrow.apache.org/blog/2023/01/05/introducing-arrow-adbc/
- https://arrow.apache.org/blog/2025/02/28/data-wants-to-be-free/
- https://github.com/apache/arrow-adbc/issues/2508
- https://component-model.bytecodealliance.org/introduction.html
- https://component-model.bytecodealliance.org/design/why-component-model.html
- https://component-model.bytecodealliance.org/design/wit.html
- https://component-model.bytecodealliance.org/design/component-model-concepts.html
- https://component-model.bytecodealliance.org/language-support.html
- https://wasi.dev/roadmap
- https://raw.githubusercontent.com/bytecodealliance/wit-bindgen/main/README.md
- https://pyo3.rs/main/ , /features.html , /free-threading.html , /performance.html
- https://github.com/mozilla/cbindgen
- https://raw.githubusercontent.com/mozilla/cbindgen/master/docs.md
- https://mozilla.github.io/uniffi-rs/latest/
- https://raw.githubusercontent.com/mozilla/uniffi-rs/main/README.md
- https://nodejs.org/api/n-api.html (only the table of contents was read)
- GitHub releases/tags API for apache/arrow, apache/arrow-adbc, PyO3/pyo3, mozilla/cbindgen, mozilla/uniffi-rs, napi-rs/napi-rs, bytecodealliance/wasmtime, wit-bindgen, jco and wasm-tools
