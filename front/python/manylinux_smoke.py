import tempfile
import pyarrow as pa
import voo

assert "site-packages" in voo.__file__, voo.__file__
d = tempfile.mkdtemp()
open(d + "/t.csv", "w").write("g,v\n1,2.5\n2,3.5\n1,4.0\n3,1.0\n")
q = voo.query('table t(g: u32, v: f64) from "t.csv";\nt |> group(g) |> agg(n: count(), s: sum(v));', d)
t = pa.RecordBatchReader.from_stream(q).read_all().sort_by("g")
assert t.to_pydict() == {"g": [1, 2, 3], "n": [2, 1, 1], "s": [6.5, 3.5, 1.0]}, t.to_pydict()
print("PASS group-by result through the Arrow stream")
try:
    voo.query("t |> limit(1);", d).__arrow_c_stream__()
    raise SystemExit("FAIL: no error for an undefined table")
except voo.VooError as e:
    print("PASS compile error raised:", str(e)[:50])
