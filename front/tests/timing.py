import os, subprocess, sys, tempfile, time, shutil
import numpy as np, pandas as pd, duckdb
BIN, N = sys.argv[1], 1_000_000
rng = np.random.default_rng(3)
df = pd.DataFrame({"a": rng.integers(0, 2**53, N, dtype=np.int64).astype(np.uint64), "g": rng.integers(0, 1000, N).astype(np.uint32),
                   "v": rng.random(N), "w": rng.integers(-1000, 1000, N), "region": rng.choice(["EU","US","APAC","LATAM","MEA","CA","UK"], N)})
d = tempfile.mkdtemp(prefix="voo-time-", dir=os.path.expanduser("~/.cache"))
df.to_csv(f"{d}/t.csv", index=False)
con = duckdb.connect(); con.execute("set threads=1")
con.sql(f"create table t as select * from read_csv('{d}/t.csv', header=true)")
HDR = 'table t(a: u64, g: u32, v: f64, w: i64, region: str) from "t.csv";\n'
cases = [("sort u64 (full output)", "t |> sort(a) |> select(a);", "select a from t order by a"),
         ("group 1000 keys, 3 aggs", "t |> group(g) |> agg(s: sum(v), n: count(), m: mean(v));", "select g, sum(v), count(*), avg(v) from t group by g order by g"),
         ("global corr", "t |> agg(r: corr(v, w));", "select corr(v, w) from t"),
         ("filter + top10", "t |> filter(v > 0.9) |> sort(a) |> limit(10);", "select * from t where v > 0.9 order by a limit 10")]
def one_thread():
    c = duckdb.connect(); c.execute("set threads=1"); return c

def best(f, k=3):
    b = 1e18
    for _ in range(k):
        t = time.perf_counter(); f(); b = min(b, time.perf_counter() - t)
    return b * 1e3
print("case,voo_total_ms,duckdb_query_ms,duckdb_csv_plus_query_ms")
for name, q, sql in cases:
    open(f"{d}/q.voo", "w").write(HDR + q + "\n")
    def run_voo():
        with open(f"{d}/out.csv", "w") as o:
            r = subprocess.run(["taskset", "-c", "4", BIN, "run", f"{d}/q.voo"], stdout=o, stderr=subprocess.PIPE, text=True)
        assert r.returncode == 0, r.stderr
    v = best(run_voo)
    dq = best(lambda: con.sql(sql).to_arrow_table())
    dc = best(lambda: one_thread().sql(sql.replace(" from t", f" from read_csv('{d}/t.csv', header=true)")).to_arrow_table(), 2)
    print(f"{name},{v:.0f},{dq:.0f},{dc:.0f}", flush=True)
shutil.rmtree(d)
