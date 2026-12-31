import os, shutil, subprocess, sys, tempfile, time, json
import numpy as np, pandas as pd, duckdb
BIN, N = sys.argv[1], 1_000_000
rng = np.random.default_rng(5)
sets = {
    "random_53bit": rng.integers(0, 2**53, N, dtype=np.int64).astype(np.uint64),
    "random_full_u64": rng.integers(0, 2**64, N, dtype=np.uint64),
    "sorted_asc": np.sort(rng.integers(0, 2**53, N, dtype=np.int64).astype(np.uint64)),
    "sorted_desc": np.sort(rng.integers(0, 2**53, N, dtype=np.int64).astype(np.uint64))[::-1].copy(),
    "few_unique_10": rng.integers(0, 10, N).astype(np.uint64),
    "all_equal": np.full(N, 42, dtype=np.uint64),
    "zipf_skewed": np.minimum(rng.zipf(1.3, N), 10**9).astype(np.uint64),
}
d = tempfile.mkdtemp(prefix="voo-dt-", dir=os.path.expanduser("~/.cache"))
H = 'table t(a: u64, k: u32) from "t.csv";\n'
def best(f, k=3):
    b = 1e18
    for _ in range(k):
        t = time.perf_counter(); f(); b = min(b, time.perf_counter() - t)
    return b * 1e3
out = []
for name, a in sets.items():
    pd.DataFrame({"a": a, "k": (a % np.uint64(1000)).astype(np.uint32)}).to_csv(f"{d}/t.csv", index=False)
    row = {"set": name}
    for label, q, sql in [("sort", "t |> sort(a) |> select(a);", "select a from read_csv('{p}', header=true, types={{'a':'UBIGINT','k':'UINTEGER'}}) order by a"),
                          ("group", "t |> group(k) |> agg(n: count());", "select k, count(*) from read_csv('{p}', header=true, types={{'a':'UBIGINT','k':'UINTEGER'}}) group by k")]:
        open(f"{d}/q.voo", "w").write(H + q + "\n")
        def v():
            with open(f"{d}/o.csv", "w") as o:
                r = subprocess.run(["taskset", "-c", "4", BIN, "run", f"{d}/q.voo"], stdout=o, stderr=subprocess.PIPE, text=True)
            assert r.returncode == 0, r.stderr
        def u():
            c = duckdb.connect(); c.execute("set threads=1"); c.sql(sql.format(p=f"{d}/t.csv")).to_arrow_table()
        row[label + "_voo"], row[label + "_duck"] = best(v), best(u)
    out.append(row); print(row, flush=True)
json.dump(out, open("/tmp/voo-verify/disttime.json", "w"))
shutil.rmtree(d)
