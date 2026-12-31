import os, shutil, subprocess, sys, tempfile
import numpy as np, pandas as pd, duckdb
BIN = sys.argv[1]
rng = np.random.default_rng(31)
N = 300_000
names = ['plain', 'a,b', 'say "hi"', '"', ',', '', ' lead', 'trail ', 'café', 'x""y', '日本', 'semi;colon', "it's", 'a,"b",c']
d = tempfile.mkdtemp(prefix="voo-q-", dir=os.path.expanduser("~/.cache"))
df = pd.DataFrame({"id": np.arange(N, dtype=np.uint64), "name": rng.choice(names, N), "v": rng.random(N)})
df.to_csv(f"{d}/t.csv", index=False)
raw = open(f"{d}/t.csv").read()
assert '"a,b"' in raw and '""' in raw, "test data was not written with quoting"
H = 'table t(id: u64, name: str, v: f64) from "t.csv";\n'
con = duckdb.connect()
con.sql(f"create table t as select * from read_csv('{d}/t.csv', header=true, types={{'id':'UBIGINT','name':'VARCHAR','v':'DOUBLE'}})")
# voo has no NULLs: an empty CSV field is an empty string, while DuckDB reads it as NULL, so compare through coalesce.
con.sql("update t set name = coalesce(name, '')")
bad = 0
def voo(q, th):
    open(f"{d}/q.voo", "w").write(H + q + "\n")
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, text=True, env={**os.environ, "VOO_THREADS": th})
    return r.returncode, r.stdout, r.stderr.replace(d, "D")
import csv, io
def rows(s): return list(csv.reader(io.StringIO(s)))[1:]
for th in ("1", "16"):
    rc, out, err = voo("t |> group(name) |> agg(n: count(), s: sum(v));", th)
    ref = con.sql("select name, count(*), sum(v) from t group by name order by name").fetchall()
    got = rows(out)
    ok = rc == 0 and len(got) == len(ref) == len(set(names)) and all(g[0] == r[0] and int(g[1]) == r[1] and abs(float(g[2]) - r[2]) < 1e-6 for g, r in zip(got, ref))
    bad += not ok; print("PASS" if ok else "FAIL", f"group by name, {th} threads", rc, err[:100])
    rc, out, err = voo("t |> sort(name, id) |> select(name, id) |> limit(2000);", th)
    ref = con.sql("select name, id from t order by name, id limit 2000").fetchall()
    got = rows(out)
    ok = rc == 0 and [(g[0], int(g[1])) for g in got] == [(r[0], r[1]) for r in ref]
    bad += not ok; print("PASS" if ok else "FAIL", f"sort by quoted string, {th} threads", rc, err[:100])
    rc, out, err = voo('t |> filter(name == "a,b") |> agg(n: count());', th)
    ref = con.sql("select count(*) from t where name = 'a,b'").fetchall()[0][0]
    ok = rc == 0 and int(rows(out)[0][0]) == ref > 0
    bad += not ok; print("PASS" if ok else "FAIL", f"filter on comma string, {th} threads", rc, out.strip()[-20:], ref)
lines = raw.splitlines()
for label, fix in [("stray quote", lambda l: l.__setitem__(200_000, '1,ab"c,0.5')), ("unterminated", lambda l: l.__setitem__(250_000, '1,"abc,0.5')),
                   ("text after quote", lambda l: l.__setitem__(120_000, '1,"ab"c,0.5')), ("embedded newline", lambda l: l.__setitem__(150_000, '1,"two\nlines",0.5'))]:
    l2 = list(lines); fix(l2)
    open(f"{d}/t.csv", "w").write("\n".join(l2) + "\n")
    res = {th: voo("t |> agg(n: count());", th) for th in ("1", "2", "7", "16", "64")}
    same = all(v == res["1"] for v in res.values()) and res["1"][0] == 1
    bad += not same; print("PASS" if same else "FAIL", f"error parity ({label})", res["1"][2].strip()[:90])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
