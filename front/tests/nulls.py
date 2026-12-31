import csv, ctypes, io, math, os, shutil, subprocess, sys, tempfile
import numpy as np, pandas as pd, duckdb, pyarrow as pa
BIN, LIB = sys.argv[1], sys.argv[2]
rng = np.random.default_rng(41)
N = 300_000
def nul(vals, p, dtype):
    s = pd.Series(vals, dtype=dtype)
    s[rng.random(N) < p] = pd.NA
    return s
df = pd.DataFrame({"id": np.arange(N, dtype=np.uint64), "k": nul(rng.integers(0, 25, N), 0.10, "UInt32"), "j": nul(rng.integers(0, 4, N), 0.20, "UInt32"),
                   "x": nul(rng.integers(-1000, 1000, N), 0.15, "Int64"), "v": pd.Series(rng.random(N)).mask(rng.random(N) < 0.15),
                   "s": rng.choice(["alpha", "beta", "gamma"], N)})
d = tempfile.mkdtemp(prefix="voo-nul-", dir=os.path.expanduser("~/.cache"))
df.to_csv(f"{d}/t.csv", index=False)
raw = open(f"{d}/t.csv").read()
assert ",," in raw, "no empty fields were written"
H = 'table t(id: u64, k: u32, j: u32, x: i64, v: f64, s: str) from "t.csv";\n'
con = duckdb.connect()
con.sql(f"create table t as select * from read_csv('{d}/t.csv', header=true, types={{'id':'UBIGINT','k':'UINTEGER','j':'UINTEGER','x':'BIGINT','v':'DOUBLE','s':'VARCHAR'}})")
bad = 0
def voo(q, th=None):
    open(f"{d}/q.voo", "w").write(H + q + "\n")
    env = {**os.environ}; env.pop("VOO_THREADS", None)
    if th: env["VOO_THREADS"] = th
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, text=True, env=env)
    return r.returncode, r.stdout, r.stderr.replace(d, "D")
def cell_ok(c, r):
    if r is None: return c == ""
    if c == "": return False
    try: return math.isclose(float(c), float(r), rel_tol=1e-9, abs_tol=1e-9)
    except ValueError: return c == str(r)
cases = [
 ("group_k_6aggs", "t |> group(k) |> agg(n: count(), sx: sum(x), mv: mean(v), lo: min(x), hi: max(v), r: corr(v, x));",
  "select k, count(*), sum(x), avg(v), min(x), max(v), corr(v, x) from t group by k order by k nulls last"),
 ("group_two_keys", "t |> group(k, j) |> agg(n: count(), s: sum(v));", "select k, j, count(*), sum(v) from t group by k, j order by k nulls last, j nulls last"),
 ("group_string", "t |> group(s) |> agg(n: count(), sx: sum(x));", "select s, count(*), sum(x) from t group by s order by s"),
 ("sort_x_asc_stable", "t |> sort(x) |> select(x, id);", "select x, id from t order by x nulls last, id"),
 ("sort_x_desc_stable", "t |> sort(x, desc: true) |> select(x, id);", "select x, id from t order by x desc nulls last, id"),
 ("sort_v_desc", "t |> sort(v, desc: true) |> select(v, id);", "select v, id from t order by v desc nulls last, id"),
 ("sort_two_keys", "t |> sort(j, x) |> select(j, x, id) |> limit(20000);", "select j, x, id from t order by j nulls last, x nulls last, id limit 20000"),
 ("filter_and", "t |> filter(x > 0 and v < 0.5) |> agg(n: count(), s: sum(x));", "select count(*), sum(x) from t where x > 0 and v < 0.5"),
 ("filter_or", "t |> filter(x > 500 or k == 3) |> agg(n: count());", "select count(*) from t where x > 500 or k = 3"),
 ("filter_not_and", "t |> filter(not (v > 0.5) and x < 0) |> agg(n: count());", "select count(*) from t where not (v > 0.5) and x < 0"),
 ("filter_arith", "t |> filter(x * 2 + 1 > 100) |> agg(n: count());", "select count(*) from t where x * 2 + 1 > 100"),
 ("is_null_and", "t |> filter(is_null(x) and v > 0.5) |> agg(n: count());", "select count(*) from t where x is null and v > 0.5"),
 ("coalesce_cmp", "t |> filter(coalesce(x, 0) > 100) |> agg(n: count(), s: sum(v));", "select count(*), sum(v) from t where coalesce(x, 0) > 100"),
 ("not_is_null_coalesce", "t |> filter(not is_null(k) and coalesce(v, 0.0) < 0.3) |> agg(n: count());", "select count(*) from t where k is not null and coalesce(v, 0.0) < 0.3"),
 ("coalesce_arith_mixed", "t |> filter(coalesce(x, 0) + coalesce(k, 1) * 2 > 50) |> agg(n: count());", "select count(*) from t where coalesce(x, 0) + coalesce(k, 1) * 2 > 50"),
 ("mutate_sum_null", "t |> mutate(y: x + 1) |> agg(n: count(), s: sum(y));", "select count(*), sum(x + 1) from t"),
 ("mutate_filter_agg", "t |> mutate(y: coalesce(x, 0) * 2 + 1, z: v * 2.0) |> filter(y > 100 and z < 1.0) |> agg(n: count(), s: sum(y));", "select count(*), sum(coalesce(x, 0) * 2 + 1) from t where coalesce(x, 0) * 2 + 1 > 100 and v * 2.0 < 1.0"),
 ("mutate_sort_null_stable", "t |> mutate(z: v * 2.0) |> sort(z, id) |> select(z, id) |> limit(5000);", "select v * 2.0, id from t order by v * 2.0 nulls last, id limit 5000"),
 ("mutate_group_key", "t |> mutate(m: coalesce(k, 99) * 1) |> group(m) |> agg(n: count());", "select coalesce(k, 99), count(*) from t group by 1 order by 1"),
 ("agg_expr_group", "t |> group(k) |> agg(s: sum(x * 2 + 1), m: mean(v * 2.0), lo: min(x - 5), n: count());", "select k, sum(x * 2 + 1), avg(v * 2.0), min(x - 5), count(*) from t group by k order by k nulls last"),
 ("agg_expr_corr", "t |> agg(r: corr(v * 2.0, x + 1));", "select corr(v * 2.0, x + 1) from t"),
 ("agg_expr_coalesce_global", "t |> agg(s: sum(coalesce(x, 0)), n: count());", "select sum(coalesce(x, 0)), count(*) from t"),
 ("agg_expr_after_filter", "t |> filter(x > 0) |> group(j) |> agg(s: sum(x * v));", "select j, sum(x * v) from t where x > 0 group by j order by j nulls last"),
 ("global_aggs", "t |> agg(n: count(), sx: sum(x), mv: mean(v), r: corr(v, x), lo: min(v));", "select count(*), sum(x), avg(v), corr(v, x), min(v) from t"),
]
for name, q, sql in cases:
    rc, out, err = voo(q)
    ref = con.sql(sql).fetchall()
    if rc != 0:
        bad += 1; print("FAIL", name, "rc", rc, err[:150]); continue
    got = list(csv.reader(io.StringIO(out)))[1:]
    ok = len(got) == len(ref) and all(len(a) == len(b) and all(cell_ok(c, r) for c, r in zip(a, b)) for a, b in zip(got, ref))
    bad += not ok
    print("PASS" if ok else "FAIL", name, f"rows voo={len(got)} duckdb={len(ref)}")
    if not ok:
        for a, b in list(zip(got, ref))[:3]: print("   voo", a, " duckdb", b)
for q in ["t |> group(k, j) |> agg(n: count(), s: sum(v), r: corr(v, x));", "t |> sort(x, desc: true) |> select(x, id);", "t |> filter(x > 500 or k == 3) |> select(id, x, k);", "t |> filter(is_null(x) or coalesce(v, 1.0) < 0.2) |> select(id, x, v);"]:
    runs = {th: voo(q, th) for th in ("1", "2", "7", "16")}
    same = all(v == runs["1"] for v in runs.values()) and runs["1"][0] == 0
    bad += not same; print("PASS" if same else "FAIL", "thread parity", q[:50])

lib = ctypes.CDLL(LIB)
lib.voo_run_stream.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint64), ctypes.c_char_p, ctypes.c_size_t]
lib.voo_run_stream.restype = ctypes.c_int
def arrow(q):
    stream = (ctypes.c_char * 40)(); first = ctypes.c_uint64(0); err = ctypes.create_string_buffer(512)
    s, b = (H + q).encode(), d.encode()
    rc = lib.voo_run_stream(s, len(s), b, len(b), ctypes.addressof(stream), ctypes.byref(first), err, 512)
    assert rc == 0, err.value
    return pa.RecordBatchReader._import_from_c(ctypes.addressof(stream)).read_all()
tbl = arrow("t |> select(id, k, x, v, s);")
for col in ("k", "x", "v"):
    exp = [r[0] for r in con.sql(f"select {col} from t order by id").fetchall()]
    got = tbl[col].to_pylist()
    ok = len(got) == len(exp) and tbl[col].null_count == sum(e is None for e in exp) > 0 and all((g is None) == (e is None) and (g is None or math.isclose(g, e, rel_tol=1e-12, abs_tol=1e-12)) for g, e in zip(got, exp))
    bad += not ok; print("PASS" if ok else "FAIL", f"arrow validity column {col}", "nulls", tbl[col].null_count)
g = arrow("t |> group(k) |> agg(n: count(), sx: sum(x));")
ref = con.sql("select k, count(*), sum(x) from t group by k order by k nulls last").fetchall()
ok = g["k"].to_pylist() == [r[0] for r in ref] and g["n"].to_pylist() == [r[1] for r in ref] and g["sx"].to_pylist() == [r[2] for r in ref] and g["k"].to_pylist()[-1] is None
bad += not ok; print("PASS" if ok else "FAIL", "arrow group with a null key")
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
