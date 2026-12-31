import os, sys, tempfile, shutil
import pyarrow as pa, polars as pl, duckdb, voo
assert "site-packages" in voo.__file__, voo.__file__
assert not os.environ.get("VOO_LIB")
print("PASS imported from", os.path.dirname(voo.__file__))
d = tempfile.mkdtemp(prefix="voo-whl-")
open(f"{d}/t.csv", "w").write("g,v\n1,2.5\n2,3.5\n1,4.0\n3,1.0\n")
q = voo.query('table t(g: u32, v: f64) from "t.csv";\nt |> group(g) |> agg(n: count(), s: sum(v));', d)
t = pa.RecordBatchReader.from_stream(q).read_all().sort_by("g")
ok = t.to_pydict() == {"g": [1, 2, 3], "n": [2, 1, 1], "s": [6.5, 3.5, 1.0]}
print("PASS" if ok else "FAIL", "pyarrow result", t.to_pydict())
p = pl.DataFrame(q).sort("g"); print("PASS" if p["s"].to_list() == [6.5, 3.5, 1.0] else "FAIL", "polars result")
dd = duckdb.connect().from_arrow(q).to_arrow_table().sort_by("g"); print("PASS" if dd["n"].to_pylist() == [2, 1, 1] else "FAIL", "duckdb result")
try:
    voo.query("t |> limit(1);", d).__arrow_c_stream__(); print("FAIL no error")
except voo.VooError as e:
    print("PASS", "compile error raised:", str(e)[:60])
shutil.rmtree(d)
