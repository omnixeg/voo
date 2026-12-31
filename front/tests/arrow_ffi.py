import ctypes, gc, os, shutil, sys, tempfile
import numpy as np, pandas as pd, pyarrow as pa, duckdb
lib = ctypes.CDLL(sys.argv[1])
lib.voo_run_stream.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint64), ctypes.c_char_p, ctypes.c_size_t]
lib.voo_run_stream.restype = ctypes.c_int

def run(src, base):
    stream = (ctypes.c_char * 40)()
    first, err = ctypes.c_uint64(0), ctypes.create_string_buffer(512)
    sb, bb = src.encode(), base.encode()
    rc = lib.voo_run_stream(sb, len(sb), bb, len(bb), ctypes.addressof(stream), ctypes.byref(first), err, 512)
    if rc != 0:
        raise RuntimeError(f"rc={rc}: {err.value.decode()}")
    return pa.RecordBatchReader._import_from_c(ctypes.addressof(stream)), first.value

def rss_mb():
    return int(open("/proc/self/statm").read().split()[1]) * 4096 / 1e6

N = 200_000
rng = np.random.default_rng(7)
df = pd.DataFrame({"a": rng.integers(0, 2**53, N, dtype=np.int64).astype(np.uint64), "g": rng.integers(0, 1000, N).astype(np.uint32),
                   "v": rng.random(N), "w": rng.integers(-1000, 1000, N), "region": rng.choice(["EU", "US", "APAC", "LATAM", "MEA", "CA", "UK"], N)})
d = tempfile.mkdtemp(prefix="voo-ffi-", dir=os.path.expanduser("~/.cache"))
df.to_csv(f"{d}/t.csv", index=False)
H = 'table t(a: u64, g: u32, v: f64, w: i64, region: str) from "t.csv";\n'
ok = True
def check(name, cond, detail=""):
    global ok; ok &= bool(cond); print(("PASS " if cond else "FAIL ") + name, detail)

reader, first = run(H + "t |> sort(a) |> select(a, g, v, w, region);", d)
tbl = reader.read_all()
con = duckdb.connect(); con.sql(f"create table t as select * from read_csv('{d}/t.csv', header=true)")
ref = con.sql("select a, g, v, w, region from t order by a").df()
check("schema types", [str(t) for t in tbl.schema.types] == ["uint64", "uint32", "double", "int64", "string"], tbl.schema.types)
check("row count", tbl.num_rows == N, tbl.num_rows)
for c in ["a", "g", "v", "w"]:
    check(f"column {c} equals duckdb", np.array_equal(tbl[c].to_numpy(), ref[c].to_numpy()))
check("column region equals duckdb", tbl["region"].to_pylist() == ref["region"].tolist())
addr = tbl["a"].chunk(0).buffers()[1].address
check("zero-copy: consumer buffer address equals producer pointer", addr == first and first != 0, f"{addr:#x} vs {first:#x}")

reader, _ = run(H + "t |> filter(v > 2.0) |> select(a, region);", d)
e = reader.read_all()
check("empty result", e.num_rows == 0 and [str(t) for t in e.schema.types] == ["uint64", "string"], e.schema.types)
try:
    run(H + "t |> filter(nope > 1);", d); check("compile error reported", False)
except RuntimeError as ex:
    check("compile error reported", "E0201" in str(ex), str(ex))
try:
    run('table m(a: i64) from "missing.csv";\nm |> limit(1);\n', d); check("runtime error reported", False)
except RuntimeError as ex:
    check("runtime error reported", "cannot read" in str(ex), str(ex))
reader, _ = run(H + "t |> group(region) |> agg(n: count(), s: sum(v));", d)
g = reader.read_all().to_pandas().sort_values("region").reset_index(drop=True)
gr = con.sql("select region, count(*) n, sum(v) s from t group by region order by region").df()
check("group-by result via arrow", g["region"].tolist() == gr["region"].tolist() and (g["n"].to_numpy() == gr["n"].to_numpy()).all() and np.allclose(g["s"], gr["s"], rtol=1e-9))

big = pd.DataFrame({"a": rng.integers(0, 2**53, 1_000_000, dtype=np.int64).astype(np.uint64), "s": rng.choice(["x", "yy", "zzz"], 1_000_000)})
big.to_csv(f"{d}/b.csv", index=False)
HB = 'table b(a: u64, s: str) from "b.csv";\n'
marks = []
for i in range(70):
    r, _ = run(HB + "b |> sort(a);", d)
    x = r.read_all(); n = x.num_rows; del x, r; gc.collect()
    marks.append(rss_mb())
growth = marks[69] - marks[39]
check("no leak over 70 runs of a 1e6-row result (RSS growth from run 40 to run 70 < 60 MB, after the allocator plateau; a real leak adds 16+ MB per run)", growth < 60, f"RSS MB: {[round(m) for m in marks]}, growth {growth:.0f}")
shutil.rmtree(d)
sys.exit(0 if ok else 1)
