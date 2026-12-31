import csv, io, os, shutil, subprocess, sys, tempfile
import numpy as np, pandas as pd, pyarrow as pa, pyarrow.parquet as pq, duckdb
BIN, BIN_NOPQ = sys.argv[1], sys.argv[2]
BIN_Z = sys.argv[3] if len(sys.argv) > 3 else None
BIN_C = sys.argv[4] if len(sys.argv) > 4 else None
d = tempfile.mkdtemp(prefix="voo-pqt-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
def voo(binp, decl, q, th="1"):
    with open(f"{d}/q.voo", "w") as fh: fh.write(decl + q + "\n")
    r = subprocess.run([binp, "run", f"{d}/q.voo"], capture_output=True, env={**os.environ, "VOO_THREADS": th}, cwd=d)
    return r.returncode, r.stdout.decode(), r.stderr.decode().replace(d, "D")
def rows(s): return list(csv.reader(io.StringIO(s, newline="")))[1:]

# ---- parity: the same data as CSV and as Parquet (8 row groups) must give byte-identical results ----
N = 300_000
rng = np.random.default_rng(21)
pool = ['plain', 'a,b', 'say "hi"', 'café', '日本語', '', ' lead', 'x😀']
i = pd.array(rng.integers(-1000, 1000, N), dtype="Int64"); i[rng.random(N) < 0.07] = pd.NA
f = rng.random(N) * 100 - 50; f[rng.random(N) < 0.07] = np.nan
b = pd.array(rng.random(N) < 0.5, dtype="boolean"); b[rng.random(N) < 0.07] = pd.NA
df = pd.DataFrame({"id": np.arange(N, dtype=np.uint64), "i": i, "u": rng.integers(0, 4_000_000_000, N).astype(np.uint32), "f": f, "b": b, "s": rng.choice(pool, N)})
dfc = df.copy()
dfc["b"] = df["b"].astype(object).map(lambda v: "" if v is pd.NA else ("true" if v else "false"))
dfc.to_csv(f"{d}/c.csv", index=False)
tbl = pa.Table.from_pandas(df, preserve_index=False)
assert str(tbl.schema.field("u").type) == "uint32" and str(tbl.schema.field("id").type) == "uint64"
pq.write_table(tbl, f"{d}/p.parquet", row_group_size=40_000, compression="snappy")
pq.write_table(tbl, f"{d}/p_none.parquet", row_group_size=40_000, compression="none")
pq.write_table(tbl, f"{d}/p_zstd.parquet", row_group_size=40_000, compression="zstd")
assert pq.ParquetFile(f"{d}/p.parquet").num_row_groups == 8
COLS = "id: u64, i: i64, u: u32, f: f64, b: bool, s: str"
DP = f'table t({COLS}) from "p.parquet";\n'
DC = f'table t({COLS}) from "c.csv";\n'
QS = [
    "t |> agg(n: count(), si: sum(i), mi: min(i), ma: max(i), sf: sum(f), af: mean(f));",
    "t |> group(s) |> agg(n: count(), sf: sum(f), mx: max(u));",
    "t |> filter(i > 0 and not b) |> sort(id) |> select(id, i, f, b) |> limit(1000);",
    "t |> filter(is_null(f)) |> agg(n: count());",
    "t |> mutate(k: coalesce(i, 0) * 2) |> agg(s: sum(k));",
    "t |> sort(s, id) |> select(s, id) |> limit(500);",
    "t |> agg(c: corr(f, i));",
    "t |> select(id, i, u, f, b, s) |> limit(3000);",
    "t |> filter(contains(s, \"a\")) |> agg(n: count(), l: sum(len(s)));",
]
for k, q in enumerate(QS):
    ref = voo(BIN, DC, q)
    for th in ("1", "16"):
        got = voo(BIN, DP, q, th)
        check(ref[0] == 0 and got == ref, f"parity csv vs parquet q{k}, {th} threads", (got[2] or "")[:80])
ref = voo(BIN, DC, QS[0])
got = voo(BIN, f'table t({COLS}) from "p_none.parquet";\n', QS[0])
check(got == ref and ref[0] == 0, "uncompressed parquet matches csv")
r = voo(BIN, f'table t({COLS}) from "p_zstd.parquet";\n', QS[0])
check(r[0] != 0 and "panicked" not in r[2], "zstd file is rejected without a panic (build without parquet-zstd)", r[2].strip()[:80])
if BIN_Z:
    for k, q in enumerate(QS):
        ref = voo(BIN, DC, q)
        got = voo(BIN_Z, f'table t({COLS}) from "p_zstd.parquet";\n', q, "16" if k % 2 else "1")
        check(ref[0] == 0 and got == ref, f"zstd parquet matches csv, q{k} (build with parquet-zstd)", (got[2] or "")[:80])

con = duckdb.connect()
row = con.sql(f"select count(*), sum(i), min(i), max(i), sum(f) from read_parquet('{d}/p.parquet')").fetchall()[0]
rc, out, err = voo(BIN, DP, "t |> agg(n: count(), si: sum(i), mi: min(i), ma: max(i), sf: sum(f));")
g = rows(out)[0] if rc == 0 else None
ok = g is not None and int(g[0]) == row[0] and int(g[1]) == row[1] and int(g[2]) == row[2] and int(g[3]) == row[3] and abs(float(g[4]) - row[4]) <= 1e-9 * max(1, abs(row[4]))
check(ok, "parquet aggregates match DuckDB", f"voo={g} duckdb={row}")
ref = {r[0]: r[1] for r in con.sql(f"select s, count(*) from read_parquet('{d}/p.parquet') group by s").fetchall()}
rc, out, err = voo(BIN, DP, "t |> group(s) |> agg(n: count());")
got = {r[0]: int(r[1]) for r in rows(out)} if rc == 0 else None
check(got == ref and len(ref) == len(pool), "parquet group-by matches DuckDB", err[:60])

# ---- physical and logical type mapping on a small file ----
M = 5
spec = {
    "i8": (pa.int8(), [-128, 0, 127, None, 5]), "i16": (pa.int16(), [-32768, 1, 32767, 0, None]),
    "i32": (pa.int32(), [None, -5, 7, 2147483647, -2147483648]), "i64c": (pa.int64(), [-5, 0, 2**63 - 1, -2**63, 7]),
    "u8": (pa.uint8(), [0, 255, 1, 2, 3]), "u16": (pa.uint16(), [0, 65535, 1, None, 3]),
    "u32c": (pa.uint32(), [0, 4_000_000_000, 2**31, 2**31 - 1, 1]), "u64c": (pa.uint64(), [0, 1, 2**63, 2**64 - 1, 5]),
    "f32": (pa.float32(), [0.1, -2.5, None, 1e10, 3.0]), "f64c": (pa.float64(), [0.1, -2.5, 1e300, -0.0, 3.0]),
    "bc": (pa.bool_(), [True, None, False, True, False]), "sc": (pa.string(), ["a", "", "é日", 'q"x', "a,b"]),
    "ls": (pa.large_string(), ["x", "y", "", "😀", "z"]),
}
pq.write_table(pa.table({k: pa.array(v, t) for k, (t, v) in spec.items()}), f"{d}/types.parquet")
VT = {"i8": "i64", "i16": "i64", "i32": "i64", "i64c": "i64", "u8": "u32", "u16": "u64", "u32c": "u32", "u64c": "u64", "f32": "f64", "f64c": "f64", "bc": "bool", "sc": "str", "ls": "str"}
for col, (t, vals) in spec.items():
    rc, out, err = voo(BIN, f'table t({col}: {VT[col]}) from "types.parquet";\n', "t |> select(%s);" % col)
    got = [(r[0] if r else "") for r in rows(out)] if rc == 0 else None
    if rc == 0 and VT[col] == "f64":
        want = [None if v is None else float(np.float32(v)) if str(t) == "float" else float(v) for v in vals]
        ok = len(got) == M and all((w is None and g == "") or (w is not None and g != "" and float(g) == w) for g, w in zip(got, want))
    else:
        want = ["" if v is None else ("true" if v is True else "false" if v is False else str(v)) for v in vals]
        ok = got == want
    check(ok, f"type {t} as {VT[col]}", f"got={got} {err[:60]}")
# the file-level defaults of nulls: a null leaves the value at its default and is reported as null
rc, out, err = voo(BIN, 'table t(i32: i64) from "types.parquet";\n', "t |> agg(n: count(), s: sum(i32));")
check(rc == 0 and rows(out)[0][0] == "5" and rows(out)[0][1] == str(-5 + 7 + 2147483647 - 2147483648), "null ints are ignored by sum", out.strip()[-40:])

# ---- errors: clear message, no panic, identical across thread counts ----
pq.write_table(pa.table({"s": pa.array(["a", None])}), f"{d}/nullstr.parquet")
pq.write_table(pa.table({"l": pa.array([[1], [2]], pa.list_(pa.int64()))}), f"{d}/list.parquet")
pq.write_table(pa.table({"ts": pa.array([0, 1, 2], pa.timestamp("us"))}), f"{d}/ts.parquet")
ERRS = [
    ("string as i64", "types.parquet", "sc: i64", "cannot be read"),
    ("negative int as u32", "types.parquet", "i32: u32", "out of range"),
    ("u64 above i64 max as i64", "types.parquet", "u64c: i64", "out of range"),
    ("f64 as i64", "types.parquet", "f64c: i64", "cannot be read"),
    ("missing column", "types.parquet", "nope: i64", "missing"),
    ("null in string column", "nullstr.parquet", "s: str", "null"),
    ("list column", "list.parquet", "l: i64", ""),
    ("timestamp as i64", "ts.parquet", "ts: i64", "cannot be read"),
]
for label, fn, c, frag in ERRS:
    res = {th: voo(BIN, f'table t({c}) from "{fn}";\n', "t |> agg(n: count());", th) for th in ("1", "16")}
    r1 = res["1"]
    check(r1[0] == 1 and "panicked" not in r1[2] and frag in r1[2].lower() and res["16"] == r1, f"error: {label}", r1[2].strip()[:90])

# ---- gzip, lz4 and brotli (feature parquet-codecs) ----
for c in ("gzip", "lz4", "brotli"):
    pq.write_table(tbl, f"{d}/p_{c}.parquet", row_group_size=40_000, compression=c)
    r = voo(BIN, f'table t({COLS}) from "p_{c}.parquet";\n', QS[0])
    check(r[0] != 0 and "panicked" not in r[2], f"{c} file is rejected without a panic (build without parquet-codecs)", r[2].strip()[:80])
    if BIN_C:
        for k, q in enumerate(QS):
            ref = voo(BIN, DC, q)
            got = voo(BIN_C, f'table t({COLS}) from "p_{c}.parquet";\n', q, "16" if k % 2 else "1")
            check(ref[0] == 0 and got == ref, f"{c} parquet matches csv, q{k} (build with parquet-codecs)", (got[2] or "")[:80])
# ---- first error in row-group order wins, whatever the thread count ----
vals = list(range(100_000)); vals[35_000] = -7; vals[65_000] = -5
pq.write_table(pa.table({"x": pa.array(vals, pa.int64())}), f"{d}/ord.parquet", row_group_size=10_000)
assert pq.ParquetFile(f"{d}/ord.parquet").num_row_groups == 10
res = {th: voo(BIN, 'table t(x: u32) from "ord.parquet";\n', "t |> agg(n: count());", th) for th in ("1", "3", "16")}
check(all(v == res["1"] for v in res.values()) and res["1"][0] == 1 and "-7" in res["1"][2] and "-5" not in res["1"][2], "first error in row-group order wins at 1, 3 and 16 threads", res["1"][2].strip()[:90])
# ---- default build (no parquet feature) gives a clear error ----
r = voo(BIN_NOPQ, DP, QS[0])
check(r[0] == 1 and "--features parquet" in r[2], "build without the feature explains how to enable it", r[2].strip()[:90])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
