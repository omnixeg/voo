import os, shutil, subprocess, sys, tempfile
import numpy as np, pyarrow as pa, pyarrow.parquet as pq
WC, WPLAIN, NATIVE_C = sys.argv[1], sys.argv[2], sys.argv[3]
d = tempfile.mkdtemp(prefix="voo-wc-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
def run(w, q, fn):
    with open(f"{d}/q.voo", "w") as f: f.write(f'table t(a: i64, b: f64, s: str, u: u64) from "{fn}";\n{q}\n')
    cmd = [NATIVE_C, "run", "q.voo"] if w is None else ["wasmtime", "run", "--dir", ".", w, "run", "q.voo"]
    r = subprocess.run(cmd, capture_output=True, cwd=d, timeout=300)
    return r.returncode, r.stdout, r.stderr
rng = np.random.default_rng(11)
N = 60_000
t = pa.table({"a": rng.integers(-9, 9, N), "b": rng.random(N), "s": [f"k{i % 7}" for i in range(N)], "u": rng.integers(0, 2**40, N, dtype=np.uint64)})
for c in ("gzip", "lz4", "brotli", "snappy"):
    pq.write_table(t, f"{d}/{c}.parquet", row_group_size=9000, compression=c)
pq.write_table(t, f"{d}/mixed.parquet", row_group_size=9000, compression={"a": "gzip", "b": "lz4", "s": "brotli", "u": "snappy"})
QS = [
    "t |> group(s) |> agg(n: count(), sa: sum(a), sb: sum(b));",
    "t |> agg(n: count(), mx: max(u), mn: min(a), c: corr(a, b));",
    "t |> sort(u, desc: true) |> limit(15) |> select(a, u, s);",
]
for c in ("gzip", "lz4", "brotli", "mixed"):
    for k, q in enumerate(QS):
        ref = run(None, q, "snappy.parquet")
        nat = run(None, q, f"{c}.parquet")
        was = run(WC, q, f"{c}.parquet")
        check(ref[0] == 0 and nat == ref, f"native codecs build: {c} file gives the same output as the snappy file, q{k}", nat[2][:60].decode(errors="replace"))
        check(was == ref, f"wasm codecs build: {c} file gives the same output as the snappy file, q{k}", was[2][:60].decode(errors="replace"))
for c in ("gzip", "lz4", "brotli", "mixed"):
    r = run(WPLAIN, QS[0], f"{c}.parquet")
    check(r[0] != 0 and b"panicked" not in r[2], f"control: plain wasm build rejects the {c} file", r[2].decode(errors="replace").strip()[:70])
r = run(WPLAIN, QS[0], "snappy.parquet")
check(r == run(None, QS[0], "snappy.parquet"), "control: plain wasm build still reads the snappy file")
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
