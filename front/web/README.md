# Voo engine for JavaScript (not published)

A thin wrapper over the WebAssembly component transpiled with `jco`.

```
cd ../wasm-component && cargo build --release --target wasm32-wasip2 && cd ../web
./build.sh
node test.mjs <path to the native voo binary>
```

```js
import { runFiles, check } from "voo-engine";
const r = runFiles(`table t(a: i64) from "t.csv";\nt |> select(a);\n`, { "t.csv": "a\n1\n2\n" });
// { ok: true, csv: "a\n1\n2\n" } or { ok: false, error: "..." }
```

No file system is used: files are passed in memory, a file that is not listed is an error, `write` and Parquet are refused. In a browser the WASI shim imports need an import map (see `../tests/browser_chrome.sh`). Not tested: bundlers, workers, other browsers, large files beyond the 1M-row run in PHASE2.md.
