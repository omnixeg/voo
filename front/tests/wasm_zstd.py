import csv, io, os, shutil, subprocess, sys, tempfile
import numpy as np, pyarrow as pa, pyarrow.parquet as pq, duckdb
WZ, WPLAIN, NATIVE = sys.argv[1], sys.argv[2], sys.argv[3]
d = tempfile.mkdtemp(prefix="voo-wz-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
def run(w, q, decl):
    with open(f"{d}/q.voo", "w") as f: f.write(decl + q + "\n")
    cmd = [NATIVE, "run", "q.voo"] if w is None else ["wasmtime", "run", "--dir", ".", w, "run", "q.voo"]
    r = subprocess.run(cmd, capture_output=True, cwd=d, timeout=300)
    return r.returncode, r.stdout, r.stderr
rng = np.random.default_rng(3)
N = 80_000
t = pa.table({"a": rng.integers(-9, 9, N), "b": rng.random(N), "s": [f"k{i % 7}" for i in range(N)], "u": rng.integers(0, 2**32, N, dtype=np.uint64)})
pq.write_table(t, f"{d}/z.parquet", row_group_size=9000, compression="zstd")
pq.write_table(t, f"{d}/sn.parquet", row_group_size=9000, compression="snappy")
cols = "a: i64, b: f64, s: str, u: u64"
QS = [
    "t |> group(s) |> agg(n: count(), sa: sum(a), sb: sum(b));",
    "t |> agg(n: count(), mx: max(u), mn: min(a), m: mean(b));",
    "t |> filter(a > 3 and contains(s, \"k1\")) |> agg(n: count());",
    "t |> sort(u, desc: true) |> limit(20) |> select(a, u);",
    "t |> mutate(k: a * 2 + 1) |> group(k) |> agg(n: count());",
    "t |> agg(c: corr(a, b));",
]
for k, q in enumerate(QS):
    ref = run(None, q, f'table t({cols}) from "z.parquet";\n')
    got = run(WZ, q, f'table t({cols}) from "z.parquet";\n')
    check(ref[0] == 0 and got == ref, f"wasm zstd parity with native, q{k}", got[2][:80].decode(errors="replace"))
    sn = run(WZ, q, f'table t({cols}) from "sn.parquet";\n')
    check(sn == ref, f"wasm zstd build also reads the snappy file identically, q{k}")
con = duckdb.connect()
ref = {r[0]: r[1] for r in con.sql(f"select s, count(*) from read_parquet('{d}/z.parquet') group by s").fetchall()}
rc, out, err = run(WZ, "t |> group(s) |> agg(n: count());", f'table t({cols}) from "z.parquet";\n')
got = {r[0]: int(r[1]) for r in list(csv.reader(io.StringIO(out.decode())))[1:]} if rc == 0 else None
check(got == ref and len(ref) == 7, "wasm zstd group-by matches DuckDB")
# controls: the build without zstd must reject the zstd file and still read snappy
rc, out, err = run(WPLAIN, QS[0], f'table t({cols}) from "z.parquet";\n')
check(rc != 0 and b"panicked" not in err, "control: wasm build without zstd rejects the zstd file", err.decode(errors="replace").strip()[:80])
rc2 = run(WPLAIN, QS[0], f'table t({cols}) from "sn.parquet";\n')
check(rc2 == run(None, QS[0], f'table t({cols}) from "sn.parquet";\n'), "control: wasm build without zstd reads the snappy file")
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
