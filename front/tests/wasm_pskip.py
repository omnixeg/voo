import os, shutil, subprocess, sys, tempfile
import pyarrow as pa, pyarrow.parquet as pq
WASM, NATIVE = sys.argv[1], sys.argv[2]
d = tempfile.mkdtemp(prefix="voo-wp-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
N = 100_000
ids = list(range(N)); x = [i // 1000 for i in ids]; y = [i % 5000 for i in ids]
yb = list(y); yb[35_000] = -7          # row 35000 is in row group 3 (x = 35), skipped by x >= 50
def table(yv): return pa.table({"id": pa.array(ids, pa.int64()), "x": pa.array(x, pa.int64()), "y": pa.array(yv, pa.int64())})
pq.write_table(table(y), f"{d}/good.parquet", row_group_size=10_000)
pq.write_table(table(yb), f"{d}/bad.parquet", row_group_size=10_000)
DECL = 'table t(id: i64, x: i64, y: u32) from "{}";\n'
def run(engine, fn, q, skip):
    with open(f"{d}/q.voo", "w") as f: f.write(DECL.format(fn) + q + "\n")
    if engine == "native":
        env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}
        if skip: env["VOO_PQ_SKIP"] = "1"
        cmd = [NATIVE, "run", "q.voo"]
    else:
        env = os.environ.copy()
        cmd = ["wasmtime", "run", "--dir", "."] + (["--env", "VOO_PQ_SKIP=1"] if skip else []) + [WASM, "run", "q.voo"]
    r = subprocess.run(cmd, capture_output=True, cwd=d, env=env, timeout=300)
    return r.returncode, r.stdout, r.stderr.decode(errors="replace")
QY = "t |> filter(x >= 50) |> agg(n: count(), sy: sum(y));"
Q2 = "t |> filter(x >= 20) |> agg(n: count(), sy: sum(y));"
for fn in ("good.parquet", "bad.parquet"):
    for skip in (False, True):
        n = run("native", fn, QY, skip); w = run("wasm", fn, QY, skip)
        check(n[0] == w[0] and n[1] == w[1], f"wasm equals native: {fn}, {'skip' if skip else 'strict'}", f"native_rc={n[0]} wasm_rc={w[0]}")
n = run("native", "bad.parquet", Q2, True); w = run("wasm", "bad.parquet", Q2, True)
check(n[0] == w[0] == 1 and "out of range" in w[2], "bad value in a kept row group: wasm skip gives the strict error like native", w[2].strip()[:70])
s = run("wasm", "bad.parquet", QY, False)
check(s[0] == 1 and "out of range" in s[2], "control: wasm strict rejects the file with a bad value in a skipped group", s[2].strip()[:70])
k = run("wasm", "bad.parquet", QY, True)
want = sum(y[i] for i in ids if x[i] >= 50)
check(k[0] == 0 and k[1].decode() == f"n,sy\n{sum(1 for i in ids if x[i] >= 50)},{want}\n", "wasm skip loads that file and matches the plain-Python oracle", k[2][:60])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
