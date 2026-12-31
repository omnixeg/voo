import os, shutil, statistics, subprocess, sys, tempfile, time
import numpy as np, pandas as pd, pyarrow as pa, pyarrow.parquet as pq, duckdb
BIN = sys.argv[1]
rng = np.random.default_rng(5)
N = 1_000_000
d = tempfile.mkdtemp(prefix="voo-pqtm-", dir=os.path.expanduser("~/.cache"))
df = pd.DataFrame({"a": rng.integers(0, 1000, N), "b": rng.random(N) * 100, "c": rng.random(N) * 100, "d": rng.random(N) * 100,
                   "e": rng.integers(-10**6, 10**6, N), "f": rng.integers(-10**6, 10**6, N), "g": rng.integers(-10**6, 10**6, N)})
df.to_csv(f"{d}/t.csv", index=False)
pq.write_table(pa.Table.from_pandas(df, preserve_index=False), f"{d}/t.parquet", row_group_size=250_000, compression="snappy")
print("file MB: csv", os.path.getsize(f"{d}/t.csv") // 10**6, "parquet", os.path.getsize(f"{d}/t.parquet") // 10**6)
cols = "a: i64, b: f64, c: f64, d: f64, e: i64, f: i64, g: i64"
Q = "t |> agg(n: count(), sa: sum(a), sb: sum(b), sc: sum(c), sd: sum(d), se: sum(e), sf: sum(f), sg: sum(g));"
def run(fn):
    with open(f"{d}/q.voo", "w") as fh: fh.write(f'table t({cols}) from "{fn}";\n{Q}\n')
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env["VOO_THREADS"] = "1"
    t0 = time.perf_counter()
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return time.perf_counter() - t0, (r.returncode, r.stdout)
con = duckdb.connect(); con.sql("set threads=1")
dq = "select count(*), sum(a), sum(b), sum(c), sum(d), sum(e), sum(f), sum(g) from read_parquet('%s/t.parquet')" % d
REPS = 7
run("t.csv"); run("t.parquet"); con.sql(dq).fetchall()
tc, tp, td, outs = [], [], [], {}
for _ in range(REPS):
    t, o = run("t.csv"); tc.append(t); outs["csv"] = o
    t, o = run("t.parquet"); tp.append(t); outs["pq"] = o
    t0 = time.perf_counter(); con.sql(dq).fetchall(); td.append(time.perf_counter() - t0)
same = outs["csv"] == outs["pq"] and outs["csv"][0] == 0
ms = lambda x: statistics.median(x) * 1000
print(f"voo csv 1 thread      {ms(tc):7.1f} ms")
print(f"voo parquet 1 thread  {ms(tp):7.1f} ms")
print(f"duckdb parquet 1 thr  {ms(td):7.1f} ms (in-process query only, no process start)")
print(f"voo csv / voo parquet {ms(tc)/ms(tp):5.2f}x   voo parquet / duckdb parquet {ms(tp)/ms(td):5.2f}x   outputs identical csv vs parquet: {same}")
shutil.rmtree(d)
