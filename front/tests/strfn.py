import csv, io, os, shutil, subprocess, sys, tempfile
import numpy as np, pandas as pd, duckdb
BIN = sys.argv[1]
rng = np.random.default_rng(99)
N = 100_000
names = ['plain', 'a,b', 'say "hi"', 'café', '日本語', '😀x', '', ' lead', 'trail  ', 'ab ab', 'xyz', 'é', 'a😀']
codes = ['Hello', '  pad  ', 'ABC', 'abc', 'MiXed Case', '', '  ', 'b', 'Banana', ' x', 'pad']
d = tempfile.mkdtemp(prefix="voo-sf-", dir=os.path.expanduser("~/.cache"))
df = pd.DataFrame({"id": np.arange(N, dtype=np.uint64), "name": rng.choice(names, N), "code": rng.choice(codes, N)})
df.to_csv(f"{d}/t.csv", index=False)
H = 'table t(id: u64, name: str, code: str) from "t.csv";\n'
con = duckdb.connect()
con.sql(f"create table t as select * from read_csv('{d}/t.csv', header=true, types={{'id':'UBIGINT','name':'VARCHAR','code':'VARCHAR'}})")
con.sql("update t set name = coalesce(name, ''), code = coalesce(code, '')")
for col, val in (("name", " lead"), ("name", ""), ("code", "  "), ("code", "  pad  ")):
    assert con.sql(f"select count(*) from t where {col} = ?", params=[val]).fetchall()[0][0] == int((df[col] == val).sum()), (col, val)
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
def voo(q, th):
    with open(f"{d}/q.voo", "w") as f: f.write(H + q + "\n")
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, env={**os.environ, "VOO_THREADS": th}, cwd=d)
    return r.returncode, r.stdout.decode(), r.stderr.decode().replace(d, "D")
def rows(s): return list(csv.reader(io.StringIO(s, newline="")))[1:]
def kfmt(v): return ("true" if v else "false") if isinstance(v, bool) else str(v)

FILTERS = [
    ("len(name) > 3", 'len(name) > 3', "length(name) > 3"),
    ("len(name) == 0", 'len(name) == 0', "length(name) = 0"),
    ("contains ascii", 'contains(name, "a,b")', "contains(name, 'a,b')"),
    ("contains cjk", 'contains(name, "本")', "contains(name, '本')"),
    ("contains empty pattern", 'contains(name, "")', "contains(name, '')"),
    ("starts_with", 'starts_with(code, "B")', "starts_with(code, 'B')"),
    ("starts_with empty pattern", 'starts_with(name, "")', "starts_with(name, '')"),
    ("ends_with spaces", 'ends_with(name, "  ")', "ends_with(name, '  ')"),
    ("ends_with emoji", 'ends_with(name, "😀x")', "ends_with(name, '😀x')"),
    ("two columns with not", 'contains(code, "a") and not contains(name, "é")', "contains(code, 'a') and not contains(name, 'é')"),
    ("upper compare", 'upper(code) == "HELLO"', "upper(code) = 'HELLO'"),
    ("lower compare", 'lower(code) == "banana"', "lower(code) = 'banana'"),
    ("trim compare", 'trim(code) == "pad"', "trim(code) = 'pad'"),
    ("len(trim) == 0", 'len(trim(code)) == 0', "length(trim(code)) = 0"),
    ("len arithmetic", 'len(code) >= 3 and len(name) < 6', "length(code) >= 3 and length(name) < 6"),
]
GROUPS = [
    ("group by upper(code)", 'upper(code)', "upper(code)"),
    ("group by lower(code)", 'lower(code)', "lower(code)"),
    ("group by trim(code)", 'trim(code)', "trim(code)"),
    ("group by len(name)", 'len(name)', "length(name)"),
    ("group by contains", 'contains(name, "a")', "contains(name, 'a')"),
    ("group by starts_with", 'starts_with(name, "t")', "starts_with(name, 't')"),
]
SCALARS = [
    ("sum len(name)", 'sum(len(name))', "sum(length(name))"),
    ("sum len(name)+len(code)", 'sum(len(name) + len(code))', "sum(length(name) + length(code))"),
]
for th in ("1", "16"):
    for label, vp, dp in FILTERS:
        rc, out, err = voo(f"t |> filter({vp}) |> agg(n: count());", th)
        ref = con.sql(f"select count(*) from t where {dp}").fetchall()[0][0]
        got = int(rows(out)[0][0]) if rc == 0 and rows(out) else None
        check(rc == 0 and got == ref and ref > 0, f"filter {label}, {th} threads", f"voo={got} duckdb={ref} {err[:60]}")
    for label, vp, dp in GROUPS:
        rc, out, err = voo(f"t |> mutate(k: {vp}) |> group(k) |> agg(n: count());", th)
        ref = {kfmt(k): n for k, n in con.sql(f"select {dp} k, count(*) from t group by k").fetchall()}
        got = {r[0]: int(r[1]) for r in rows(out)} if rc == 0 else None
        check(rc == 0 and got == ref and len(ref) > 1, f"{label}, {th} threads", f"groups voo={len(got or {})} duckdb={len(ref)} {err[:60]}")
    for label, vp, dp in SCALARS:
        rc, out, err = voo(f"t |> agg(s: {vp});", th)
        ref = int(con.sql(f"select {dp} from t").fetchall()[0][0])
        got = int(rows(out)[0][0]) if rc == 0 and rows(out) else None
        check(rc == 0 and got == ref, f"{label}, {th} threads", f"voo={got} duckdb={ref} {err[:60]}")
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
