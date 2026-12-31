import gc, os, shutil, sys, tempfile
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "python"))
import numpy as np, pandas as pd, pyarrow as pa, polars as pl, duckdb
import voo

N = 200_000
rng = np.random.default_rng(11)
df = pd.DataFrame({"a": rng.integers(0, 2**53, N, dtype=np.int64).astype(np.uint64), "g": rng.integers(0, 50, N).astype(np.uint32),
                   "v": rng.random(N), "region": rng.choice(["EU", "US", "APAC"], N)})
d = tempfile.mkdtemp(prefix="voo-cap-", dir=os.path.expanduser("~/.cache"))
df.to_csv(f"{d}/t.csv", index=False)
H = 'table t(a: u64, g: u32, v: f64, region: str) from "t.csv";\n'
ok = True
def check(name, cond, detail=""):
    global ok; ok &= bool(cond); print(("PASS " if cond else "FAIL ") + name, detail)

q = voo.query(H + "t |> sort(a) |> select(a, g, v, region);", d)
ref = duckdb.connect().sql(f"select a, g, v, region from read_csv('{d}/t.csv', header=true) order by a").df()
check("object has __arrow_c_stream__", hasattr(q, "__arrow_c_stream__"))

tbl = pa.RecordBatchReader.from_stream(q).read_all()
check("pyarrow from_stream: rows and values", tbl.num_rows == N and np.array_equal(tbl["a"].to_numpy(), ref["a"].to_numpy()) and np.allclose(tbl["v"].to_numpy(), ref["v"].to_numpy()) and tbl["region"].to_pylist() == ref["region"].tolist())
addr = tbl["a"].chunk(0).buffers()[1].address
check("pyarrow zero-copy: buffer address equals producer pointer", addr == q.first_buffer_address != 0, f"{addr:#x} vs {q.first_buffer_address:#x}")
check("pyarrow pa.table(obj) works", pa.table(q).num_rows == N)

try:
    p = pl.DataFrame(q)
    check("polars consumes the object", p.height == N and p["g"].dtype == pl.UInt32 and np.array_equal(p["a"].to_numpy(), ref["a"].to_numpy()), p.dtypes)
except Exception as e:
    check("polars consumes the object", False, repr(e)[:200])
try:
    dd = duckdb.connect().from_arrow(q).df()
    check("duckdb consumes the object", len(dd) == N and np.array_equal(dd["a"].to_numpy(), ref["a"].to_numpy()))
except Exception as e:
    check("duckdb consumes the object", False, repr(e)[:200])

for _ in range(50):
    c = q.__arrow_c_stream__(); del c
gc.collect()
check("unconsumed capsules are released without crashing (50)", len(voo._live) == 0, f"live={len(voo._live)}")
try:
    pa.RecordBatchReader.from_stream(voo.query(H + "t |> filter(nope > 1);", d))
    check("compile error raises VooError", False)
except voo.VooError as e:
    check("compile error raises VooError", e.code == 22 and "E0201" in str(e), str(e)[:100])
shutil.rmtree(d)
sys.exit(0 if ok else 1)
