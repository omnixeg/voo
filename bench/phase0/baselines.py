import os, sys, time
import numpy as np, pyarrow as pa, polars as pl, duckdb

n = int(sys.argv[1]); threads = int(sys.argv[2])
rng = np.random.default_rng(1)
a = rng.integers(0, 2**64, size=n, dtype=np.uint64)
k100 = rng.integers(0, 100, n, dtype=np.uint32)
k1m = rng.integers(0, 1_000_000, n, dtype=np.uint32)
v = rng.random(n)
x = 1e9 + rng.random(n)
y = 0.5 * x + 0.5 * (1e9 + rng.random(n))
tbl = pa.table({"a": a, "k100": k100, "k1m": k1m, "v": v, "x": x, "y": y})
df = pl.from_arrow(tbl)
con = duckdb.connect()
con.execute(f"SET threads={threads}")
con.register("t", tbl)

def best(f, reps=3):
    b = 1e18
    for _ in range(reps):
        t = time.perf_counter(); f(); b = min(b, time.perf_counter() - t)
    return b * 1e3

def duck(q):
    return lambda: con.sql(q).to_arrow_table()

tag = f"threads={threads}"
jobs = [
    ("sort_random_u64", "-", lambda: df.select("a").sort("a"), duck("SELECT a FROM t ORDER BY a")),
    ("groupby_sum", "100", lambda: df.group_by("k100").agg(pl.col("v").sum()), duck("SELECT k100, sum(v) FROM t GROUP BY k100")),
    ("groupby_sum", "1000000", lambda: df.group_by("k1m").agg(pl.col("v").sum()), duck("SELECT k1m, sum(v) FROM t GROUP BY k1m")),
    ("corr_f64", "shift=1e9", lambda: df.select(pl.corr("x", "y")), duck("SELECT corr(x, y) FROM t")),
]
print("impl,kernel,n,param,best_ms")
for name, param, pf, df_ in jobs:
    print(f"polars-{pl.__version__}-{tag},{name},{n},{param},{best(pf):.2f}", flush=True)
    print(f"duckdb-{duckdb.__version__}-{tag},{name},{n},{param},{best(df_):.2f}", flush=True)
print("#check polars corr", df.select(pl.corr("x", "y")).item(), "duckdb corr", con.execute("SELECT corr(x,y) FROM t").fetchone()[0])
