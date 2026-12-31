import csv, math, os, subprocess, sys, tempfile
import numpy as np, pandas as pd, duckdb
BIN = sys.argv[1]
N = 200_000
rng = np.random.default_rng(7)
df = pd.DataFrame({
    "a": rng.integers(0, 2**53, N, dtype=np.int64).astype(np.uint64),
    "g": rng.integers(0, 1000, N).astype(np.uint32),
    "v": rng.random(N),
    "w": rng.integers(-1000, 1000, N),
    "region": rng.choice(["EU", "US", "APAC", "LATAM", "MEA", "CA", "UK"], N),
})
d = tempfile.mkdtemp(prefix="voo-e2e-", dir=os.path.expanduser("~/.cache"))
df.to_csv(f"{d}/e2e.csv", index=False)
con = duckdb.connect()
con.sql(f"create table t as select * from read_csv('{d}/e2e.csv', header=true)")
HDR = 'table t(a: u64, g: u32, v: f64, w: i64, region: str) from "e2e.csv";\n'
cases = [
    ("sort_all_u64", "t |> sort(a) |> select(a);", "select a from t order by a"),
    ("group_u32_5aggs", "t |> group(g) |> agg(s: sum(v), n: count(), m: mean(v), lo: min(w), hi: max(w));",
     "select g, sum(v), count(*), avg(v), min(w), max(w) from t group by g order by g"),
    ("group_str_corr_intsum", "t |> group(region) |> agg(r: corr(v, w), sw: sum(w), sg: sum(g));",
     "select region, corr(v, w), sum(w), sum(g) from t group by region order by region"),
    ("filter_global_agg", "t |> filter(v > 0.5 and g < 100) |> agg(n: count(), s: sum(v), r: corr(v, w));",
     "select count(*), sum(v), corr(v, w) from t where v > 0.5 and g < 100"),
    ("two_key_group", "t |> group(region, g) |> agg(n: count());",
     "select region, g, count(*) from t group by region, g order by region, g"),
    ("top10_by_sum", "t |> group(g) |> agg(s: sum(v)) |> sort(s, desc: true) |> limit(10);",
     "select g, sum(v) s from t group by g order by s desc limit 10"),
    ("filter_sort_limit", "t |> filter(g < 5 and w >= 0) |> sort(w, a) |> limit(50) |> select(w, a);",
     "select w, a from t where g < 5 and w >= 0 order by w, a limit 50"),
    ("sort_i64_neg_asc", "t |> sort(w) |> select(w);", "select w from t order by w"),
    ("sort_i64_neg_desc", "t |> sort(w, desc: true) |> select(w);", "select w from t order by w desc"),
    ("sort_f64_asc", "t |> sort(v) |> select(v);", "select v from t order by v"),
    ("sort_u32_desc", "t |> sort(g, desc: true) |> select(g);", "select g from t order by g desc"),
    ("sort_desc_str_float", "t |> sort(region, v, desc: true) |> limit(100) |> select(region, v);",
     "select region, v from t order by region desc, v desc limit 100"),
]
def same(x, y):
    try:
        fx, fy = float(x), float(y)
    except (TypeError, ValueError):
        return str(x) == str(y)
    return math.isclose(fx, fy, rel_tol=1e-9, abs_tol=1e-9)
bad = 0
for name, q, sql in cases:
    open(f"{d}/q.voo", "w").write(HDR + q + "\n")
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, text=True)
    if r.returncode != 0:
        print("FAIL", name, "exit", r.returncode, r.stderr[:300]); bad += 1; continue
    rows = list(csv.reader(r.stdout.splitlines()))[1:]
    ref = con.sql(sql).fetchall()
    ok = len(rows) == len(ref) and all(len(a) == len(b) and all(same(x, y) for x, y in zip(a, b)) for a, b in zip(rows, ref))
    print("PASS" if ok else "FAIL", name, f"rows voo={len(rows)} duckdb={len(ref)}")
    if not ok:
        bad += 1
        for a, b in list(zip(rows, ref))[:3]: print("   voo", a, " duckdb", b)
import shutil; shutil.rmtree(d)
sys.exit(1 if bad else 0)
