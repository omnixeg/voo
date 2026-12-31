import os, shutil, subprocess, sys, tempfile
import pyarrow as pa, pyarrow.parquet as pq
BIN = sys.argv[1]
d = tempfile.mkdtemp(prefix="voo-sk-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
N, RG = 100_000, 10_000
ids = list(range(N))
x = [None if 60_000 <= i < 70_000 or i % 997 == 0 else i // 1000 for i in ids]
f = [None if i % 1013 == 0 else (float("nan") if i % 1511 == 0 else i * 0.5) for i in ids]
u = [3_000_000_000 + i // 100 for i in ids]
y = [i % 5000 for i in ids]
s = [f"k{i % 7}" for i in ids]
def table(yv): return pa.table({"id": pa.array(ids, pa.int64()), "x": pa.array(x, pa.int64()), "f": pa.array(f, pa.float64()), "u": pa.array(u, pa.uint32()), "y": pa.array(yv, pa.int64()), "s": pa.array(s)})
ybad = list(y); ybad[35_000] = -7
pq.write_table(table(y), f"{d}/main.parquet", row_group_size=RG)
pq.write_table(table(ybad), f"{d}/bad.parquet", row_group_size=RG)
pq.write_table(table(ybad), f"{d}/nostats.parquet", row_group_size=RG, write_statistics=False)
assert pq.ParquetFile(f"{d}/main.parquet").num_row_groups == 10
DECL = 'table t(id: i64, x: i64, f: f64, u: i64, y: i64, s: str) from "{}";\n'
DECLU = 'table t(id: i64, x: i64, f: f64, u: i64, y: u32, s: str) from "{}";\n'
def run(fn, q, skip, th="1", decl=DECL):
    with open(f"{d}/q.voo", "w") as fh: fh.write(decl.format(fn) + q + "\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}
    env["VOO_THREADS"] = th
    if skip: env["VOO_PQ_SKIP"] = "1"
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout.decode(), r.stderr.decode().replace(d, "D")
OPS = {"<": lambda a, b: a < b, "<=": lambda a, b: a <= b, ">": lambda a, b: a > b, ">=": lambda a, b: a >= b, "==": lambda a, b: a == b, "!=": lambda a, b: a != b}
def c(v, op, lit): return v is not None and OPS[op](v, lit)
R = lambda i: {"id": ids[i], "x": x[i], "f": f[i], "u": u[i], "y": y[i]}
CASES = [
    ("x >= 50", lambda r: c(r["x"], ">=", 50)), ("x > 49", lambda r: c(r["x"], ">", 49)), ("x > 50", lambda r: c(r["x"], ">", 50)),
    ("x < 10", lambda r: c(r["x"], "<", 10)), ("x <= 9", lambda r: c(r["x"], "<=", 9)), ("x <= 10", lambda r: c(r["x"], "<=", 10)), ("x < 11", lambda r: c(r["x"], "<", 11)),
    ("x == 25", lambda r: c(r["x"], "==", 25)), ("x == 29", lambda r: c(r["x"], "==", 29)), ("x == 30", lambda r: c(r["x"], "==", 30)),
    ("x != 25", lambda r: c(r["x"], "!=", 25)), ("5 < x", lambda r: c(r["x"], ">", 5)), ("40 >= x", lambda r: c(r["x"], "<=", 40)), ("49 <= x", lambda r: c(r["x"], ">=", 49)),
    ("x > -5", lambda r: c(r["x"], ">", -5)), ("x < -1", lambda r: c(r["x"], "<", -1)), ("x > 1000000", lambda r: c(r["x"], ">", 1000000)), ("x >= 0", lambda r: c(r["x"], ">=", 0)),
    ("x > 20 and x < 40", lambda r: c(r["x"], ">", 20) and c(r["x"], "<", 40)), ("x > 20 or x < 5", lambda r: c(r["x"], ">", 20) or c(r["x"], "<", 5)),
    ("x + 1 > 50", lambda r: r["x"] is not None and r["x"] + 1 > 50), ("id >= 95000 and x > 0", lambda r: c(r["id"], ">=", 95000) and c(r["x"], ">", 0)),
    ("f > 40000.0", lambda r: c(r["f"], ">", 40000.0)), ("f < 100.0", lambda r: c(r["f"], "<", 100.0)), ("f >= 49999.5", lambda r: c(r["f"], ">=", 49999.5)),
    ("f == 2.5", lambda r: c(r["f"], "==", 2.5)), ("f > 4999", lambda r: c(r["f"], ">", 4999)), ("f <= 5000", lambda r: c(r["f"], "<=", 5000)),
    ("u > 100", lambda r: c(r["u"], ">", 100)), ("u < 3000000500", lambda r: c(r["u"], "<", 3000000500)), ("u >= 3000000999", lambda r: c(r["u"], ">=", 3000000999)),
    ("u > 3000000499", lambda r: c(r["u"], ">", 3000000499)), ("u < 3000000000", lambda r: c(r["u"], "<", 3000000000)),
]
for pred, fn in CASES:
    kept = [i for i in ids if fn(R(i))]
    want_n, want_s = len(kept), sum(kept)
    q = f"t |> filter({pred}) |> agg(n: count(), si: sum(id));"
    for th in ("1", "16"):
        st = run("main.parquet", q, False, th); sk = run("main.parquet", q, True, th)
        ok = st == sk
        if want_n: ok = ok and st[0] == 0 and st[1] == f"n,si\n{want_n},{want_s}\n"
        else: ok = ok and st[0] == 1 and "empty input" in st[2]
        check(ok, f"filter({pred}), {th} threads: skip equals strict and the oracle ({want_n} rows)", f"{sk[1]!r} {sk[2][:50]!r}")
QY = "t |> filter(x >= 50) |> agg(n: count(), sy: sum(y));"
kept = [i for i in ids if c(x[i], ">=", 50)]
want = f"n,sy\n{len(kept)},{sum(y[i] for i in kept)}\n"
st = run("bad.parquet", QY, False, "1", DECLU); sk = run("bad.parquet", QY, True, "1", DECLU)
check(st[0] == 1 and "out of range" in st[2], "strict rejects the file with a negative value in a u32 column", st[2].strip()[:70])
check(sk[0] == 0 and sk[1] == want, "skip mode loads it when that value sits in a skipped row group and matches the oracle", f"{sk[1]!r} {sk[2][:60]!r}")
Q2 = "t |> filter(x >= 20) |> agg(n: count(), sy: sum(y));"
st = run("bad.parquet", Q2, False, "1", DECLU); sk = run("bad.parquet", Q2, True, "1", DECLU)
check(st[0] == 1 and sk == st, "the same bad value in a kept row group gives the strict error in skip mode", st[2].strip()[:70])
st = run("nostats.parquet", QY, False, "1", DECLU); sk = run("nostats.parquet", QY, True, "1", DECLU)
check(st[0] == 1 and sk == st, "control: without statistics nothing is skipped and the error stays", sk[2].strip()[:70])
QU = "t |> filter(y > 0) |> agg(n: count());"
st = run("bad.parquet", QU, False, "1", DECLU); sk = run("bad.parquet", QU, True, "1", DECLU)
check(st[0] == 1 and sk == st, "filter on the u32 column itself: statistics are not used, same error", sk[2].strip()[:70])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
