import csv, math, os, shutil, subprocess, sys, tempfile
import numpy as np, pandas as pd, duckdb
BIN = sys.argv[1]
N = 300_000
rng = np.random.default_rng(21)
u64 = lambda x: np.asarray(x).astype(np.uint64)
sets = {
    "random_53bit": u64(rng.integers(0, 2**53, N, dtype=np.int64)),
    "random_full_u64": rng.integers(0, 2**64, N, dtype=np.uint64),
    "sorted_asc": np.sort(u64(rng.integers(0, 2**53, N, dtype=np.int64))),
    "sorted_desc": np.sort(u64(rng.integers(0, 2**53, N, dtype=np.int64)))[::-1].copy(),
    "few_unique_10": u64(rng.integers(0, 10, N)),
    "all_equal": np.full(N, 42, dtype=np.uint64),
    "zipf_skewed": u64(np.minimum(rng.zipf(1.3, N), 10**9)),
    "small_range_with_extremes": np.concatenate([rng.integers(0, 100, N - 4).astype(np.uint64), np.array([0, 2**64 - 1, 2**63, 2**63 - 1], dtype=np.uint64)]),
}
d = tempfile.mkdtemp(prefix="voo-dist-", dir=os.path.expanduser("~/.cache"))
bad = 0
def close(x, y):
    try: return math.isclose(float(x), float(y), rel_tol=1e-9, abs_tol=1e-9)
    except ValueError: return x == y
for name, a in sets.items():
    assert a.dtype == np.uint64 and len(a) == N, (name, a.dtype, len(a))
    if name == "small_range_with_extremes":
        assert int(a.max()) == 2**64 - 1 and (a == 2**63).any() and (a == 2**63 - 1).any(), "extremes missing"
    if name == "random_full_u64":
        assert int(a.max()) > 2**63, "full-range set has no values above 2**63"
    k = (a % np.uint64(1000)).astype(np.uint32)
    w = rng.integers(-10**6, 10**6, N)
    v = rng.random(N)
    pd.DataFrame({"a": a, "k": k, "w": w, "v": v}).to_csv(f"{d}/t.csv", index=False)
    con = duckdb.connect()
    con.sql(f"create table t as select * from read_csv('{d}/t.csv', header=true, types={{'a':'UBIGINT','k':'UINTEGER','w':'BIGINT','v':'DOUBLE'}})")
    H = 'table t(a: u64, k: u32, w: i64, v: f64) from "t.csv";\n'
    cases = [("sort_a_asc", "t |> sort(a) |> select(a);", "select a from t order by a"),
             ("sort_a_desc", "t |> sort(a, desc: true) |> select(a);", "select a from t order by a desc"),
             ("sort_w", "t |> sort(w) |> select(w);", "select w from t order by w"),
             ("group_k", "t |> group(k) |> agg(n: count(), s: sum(v), lo: min(w), hi: max(a));", "select k, count(*), sum(v), min(w), max(a) from t group by k order by k"),
             ("group_a_top5", "t |> group(a) |> agg(n: count()) |> sort(n, desc: true) |> limit(5);", "select a, count(*) n from t group by a order by n desc, a limit 5")]
    for cname, q, sql in cases:
        open(f"{d}/q.voo", "w").write(H + q + "\n")
        r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, text=True)
        if r.returncode != 0:
            print("FAIL", name, cname, r.stderr[:200]); bad += 1; continue
        rows = list(csv.reader(r.stdout.splitlines()))[1:]
        ref = con.sql(sql).fetchall()
        if cname == "group_a_top5":
            # ties on count make row choice ambiguous: compare the multiset of counts and that each returned (a, n) exists in duckdb
            full = {(int(x), int(c)) for x, c in con.sql("select a, count(*) from t group by a").fetchall()}
            ok = [int(r_[1]) for r_ in rows] == [int(r_[1]) for r_ in ref] and all((int(r_[0]), int(r_[1])) in full for r_ in rows)
        else:
            ok = len(rows) == len(ref) and all(len(x) == len(y) and all(close(p, q_) for p, q_ in zip(x, y)) for x, y in zip(rows, ref))
        if not ok:
            bad += 1; print("FAIL", name, cname, f"voo={len(rows)} duckdb={len(ref)}", rows[:2], ref[:2])
    print("done", name, "(5 queries)")
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
