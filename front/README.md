# Voo front end (pipe-first design)

Status: experimental. It follows `docs/PLAN.md`, not the generic grammar in the repo root. See `docs/PHASE0.md`, `docs/PHASE1.md` and `docs/PHASE2.md` for measurements, tests and known limits.

## Build and run
```bash
cd front
cargo build --release
./target/release/voo check examples/report.voo        # type-check, exit 0 if ok
./target/release/voo check --json examples/broken.voo  # structured diagnostics for tools and agents
./target/release/voo check --fix examples/broken.voo   # prints the source with MachineApplicable fixes applied
./target/release/voo plan examples/report.voo          # operator tree
./target/release/voo run examples/report.voo           # executes over CSV, prints CSV
```
Paths in `table ... from "file.csv"` are relative to the `.voo` file. `VOO_THREADS=n` sets the thread count for the native CSV loader and filter.

## Language in one example
```
table orders(id: u64, region: str, amount: f64, qty: u32) from "orders.csv";
orders |> filter(amount > 5.0) |> group(region) |> agg(total: sum(amount), n: count()) |> sort(total, desc: true) |> limit(10);
```
`corr` of a group with a single row is `NaN`, as in DuckDB (checked on `examples/report.voo`).

Conditions combine with `and`, `or` and `not`, compare with `==`, `!=`, `<`, `<=`, `>`, `>=` (`&&`, `||` and `!` are errors, and `check --json` suggests the replacement). In filter expressions `is_null(x)` and `coalesce(x, fallback)` handle nulls, but only numeric and bool columns can be null: an empty string field is an empty string, so on a `str` column `is_null` matches nothing and `coalesce` changes nothing; test for it with `note == ""`, or `trim(note) == ""` to include whitespace-only values. String functions: `len(s)` (characters), `upper(s)`, `lower(s)`, `trim(s)`, `contains(s, p)`, `starts_with(s, p)`, `ends_with(s, p)`; they also work inside `mutate` and aggregate expressions.

Stages: `filter sort limit select mutate group agg write` (`mutate(total: amount * 2.0)` adds computed columns). Aggregates: `sum mean min max count corr`; their arguments can be expressions, e.g. `sum(amount * qty)`. Types: `u32 u64 i64 f64 str bool`. Grammar: `grammar/voo.ebnf`.

## Python
`python/build_wheel.sh` builds a Linux x86_64 wheel. Then `voo.query(source, base_dir)` returns an object with `__arrow_c_stream__`, readable by pyarrow, polars and DuckDB.

## Tests
`cargo test`, plus the scripts in `tests/*.py` (they need a Python environment with duckdb, polars, pyarrow, numpy and pandas).

## Limits
CSV, or Parquet in a build with `--features parquet` (see below). An empty numeric or bool field is null (nulls sort last, aggregates ignore them); an empty string field stays an empty string. Quoted fields may contain newlines. Sort runs in parallel on large inputs. Grouping runs in parallel only in the fused case (one integer or string key directly over a CSV scan, with `count`, `sum`, `min` or `max` over integer columns, at 2 or more threads, no empty integer fields, no quotes); every other grouping is single-threaded. No general speed advantage over DuckDB is established: it is faster on integer group-by at 8 threads and integer sort at 1 thread, and slower on string group-by, string sort at 8 threads and the `contains` filter (`docs/PHASE2.md`).

## Other builds
- `cargo build --features parquet` reads `.parquet` tables (snappy or uncompressed); `--features parquet-zstd` also reads zstd (needs a C compiler). `build_wasm_zstd.sh` builds a `wasm32-wasip1` version using `zig cc` from the `ziglang` pip package.
- `--features parquet-codecs` adds gzip, lz4 and brotli (pure Rust, no C compiler; it builds for `wasm32-wasip1` too).
- `wasm-component/` builds a Wasm component exporting `voo:engine/query@0.1.0` (`check`, `run`): `cargo build --release --target wasm32-wasip2` inside that directory.
- `python/build_manylinux.sh` builds a `manylinux_2_28_x86_64` wheel in a Docker container.
- Details, tests and limits: `docs/PHASE2.md`.

## Settings (environment variables)
All of these except `VOO_LAZY_VALIDATE` and `VOO_PQ_SKIP` change speed only, never results; they exist for tests and debugging.
- `VOO_THREADS=n`: thread count for the native CSV loader and filter (Wasm builds always use one thread).
- `VOO_NO_VEC=1`: evaluate filters, `mutate` and expression aggregates row by row instead of in typed chunks.
- `VOO_VEC_CHUNK=n`: rows per chunk for that vectorised evaluation (default 65536).
- `VOO_NO_TOPK=1`: always fully sort for `sort |> limit(k)` instead of selecting the first k rows.
- `VOO_NO_FUSE=1`: do not use the fused path for a group-by with one integer key over a CSV file; build the table first and then aggregate. Results, error messages and exit codes are the same either way (`tests/fused_diff.py` compares them).
- `VOO_LAZY_VALIDATE=1`: for a filter directly over a CSV scan, parse the filter's columns first and the other columns only for kept rows. **This accepts some files the default rejects** (a malformed value in an unread column of a rejected row); it is faster only for selective filters.
- `VOO_PQ_SKIP=1` (needs `--features parquet`): for a filter that is a conjunction of `column <op> number` comparisons directly over a `.parquet` table, skip row groups whose min/max statistics exclude every row. **This accepts some files the default rejects** (a malformed value in a skipped group).

## Common mistakes

- Every statement ends with `;`, including the last one.
- Equality is `==` (a single `=` is an error, and `check --json` suggests the fix): `t |> filter(region == "north");`. Naming an output column uses `:`, not `=`: `mutate(total: price * qty)`.
- Aggregates need a name: `t |> agg(r: corr(qty, price));` and `t |> group(region) |> agg(total: sum(qty));`
- One `sort` takes all keys. The option `desc: true` applies to every key that is not wrapped: `t |> sort(region, price, desc: true);` sorts both keys descending. For mixed directions wrap a key: `t |> sort(region, desc(price));` is region ascending, price descending (`asc(col)` also exists). There is no `region asc` syntax, and a second `sort` re-sorts everything by its own keys instead of adding a key.

## Web and in-memory use

- `voo_front::run_in_memory(source, files)` runs a program on file contents passed in memory (a map from the path as written in `from "..."` to the file text). The disk is never read or written: a file that is not listed is an error, and `write` and Parquet input are refused.
- The WIT component exports it as `run-files(source, files)` next to `check` and `run`. `web/` is a small JavaScript package over the component transpiled with `jco` (`web/build.sh`, `node web/test.mjs <native voo>`); it is not published. The component must be rebuilt after every engine change.
- Tried so far: Node and headless Chrome 158 on a 5-row input and on 1M rows (`tests/browser_chrome.sh`, `tests/jco_node.mjs`). Not tried: other browsers, workers, bundlers, files larger than the 1M-row test.

## Performance notes

- On Linux (x86_64 and aarch64) the `voo` binary uses a global allocator that maps buffers of 4 MiB or more with `MADV_HUGEPAGE`. It probes once whether transparent huge pages are usable and otherwise uses the system allocator. It is not used by the Python library, the Arrow C export or Wasm builds.
- Measured numbers, their noise and every experiment that failed are in `../docs/PHASE2.md`; the current laptop comparison with DuckDB is in the section "DuckDB comparison at 1 and 8 threads after the fused group-by" (the two Colab sections before it are a different machine and DuckDB version). Voo is faster than DuckDB on integer group-by at 8 threads and on integer sort at 1 thread, and slower on string group-by, string sort at 8 threads and the `contains` filter.

