import sys, subprocess, tempfile, os, numpy as np, duckdb, polars as pl
n = 2_000_000
d = tempfile.mkdtemp(prefix="voo-xcheck-", dir=os.path.expanduser("~/.cache"))
out = subprocess.run(["./target/release/voo-phase0", str(n), "dump", d], capture_output=True, text=True, check=True).stdout
voo = {}
for line in out.strip().splitlines():
    for kv in line.split():
        k, v = kv.split("="); voo[k] = float(v) if "." in v or "e" in v else int(v)
a = np.fromfile(f"{d}/a.bin", dtype="<u8"); k = np.fromfile(f"{d}/k.bin", dtype="<u4")
v = np.fromfile(f"{d}/v.bin", dtype="<f8"); x = np.fromfile(f"{d}/x.bin", dtype="<f8"); y = np.fromfile(f"{d}/y.bin", dtype="<f8")
assert len(a) == len(k) == len(v) == len(x) == len(y) == n
con = duckdb.connect()
import pyarrow as pa
t = pa.table({"a": a, "k": k, "v": v, "x": x, "y": y}); con.register("t", t)
ok = True
def check(name, cond, detail):
    global ok; ok &= bool(cond); print(("PASS " if cond else "FAIL ") + name, detail)
s = con.sql("select a from t order by a").to_arrow_table().column(0).to_numpy()
check("sort first/mid/last vs duckdb", (voo["sort_first"], voo["sort_mid"], voo["sort_last"]) == (int(s[0]), int(s[n//2]), int(s[-1])), (voo["sort_first"], int(s[0])))
ps = pl.DataFrame({"a": a}).sort("a")["a"].to_numpy()
check("sort first/mid/last vs polars", (voo["sort_first"], voo["sort_mid"], voo["sort_last"]) == (int(ps[0]), int(ps[n//2]), int(ps[-1])), "")
g = con.sql("select count(*), sum(s), sum(c) from (select k, sum(v) s, count(*) c from t group by k)").fetchall()[0]
check("group count", voo["groups"] == g[0], (voo["groups"], g[0]))
check("group total rel err < 1e-9", abs(voo["group_total"] - g[1]) / abs(g[1]) < 1e-9, (voo["group_total"], g[1]))
check("group row count", voo["group_count"] == g[2], (voo["group_count"], g[2]))
dc = con.sql("select corr(x, y), var_samp(x) from t").fetchall()[0]
pc = pl.DataFrame({"x": x, "y": y}).select(pl.corr("x", "y")).item()
ref = np.corrcoef(x - 1e9, y - 1e9)[0, 1]; rv = np.var(x - 1e9, ddof=1)
print("corr voo/duckdb/polars/shifted-numpy:", voo["corr"], dc[0], pc, ref)
check("corr vs shifted numpy ref (<1e-6)", abs(voo["corr"] - ref) < 1e-6, abs(voo["corr"] - ref))
check("var vs shifted numpy ref (rel<1e-6)", abs(voo["var_x"] - rv) / rv < 1e-6, (voo["var_x"], rv))
check("chunked corr vs shifted numpy ref (<1e-9)", abs(voo["corr_chunked"] - ref) < 1e-9, abs(voo["corr_chunked"] - ref))
check("chunked var vs shifted numpy ref (rel<1e-9)", abs(voo["var_chunked"] - rv) / rv < 1e-9, (voo["var_chunked"], rv))
print("chunked corr error vs ref:", abs(voo["corr_chunked"] - ref))
print("duckdb var_samp(x):", dc[1], " (true ~", rv, ")")
print("voo corr error vs ref:", abs(voo["corr"] - ref), " duckdb:", abs(dc[0] - ref), " polars:", abs(pc - ref))
sys.exit(0 if ok else 1)
