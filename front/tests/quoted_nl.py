import csv, io, os, shutil, subprocess, sys, tempfile
import numpy as np, pandas as pd, duckdb
BIN = sys.argv[1]
rng = np.random.default_rng(77)
d = tempfile.mkdtemp(prefix="voo-qn-", dir=os.path.expanduser("~/.cache"))
bad = 0
def voo(q, th, hdr):
    with open(f"{d}/q.voo", "w") as f: f.write(hdr + q + "\n")
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, env={**os.environ, "VOO_THREADS": th}, cwd=d)
    return r.returncode, r.stdout.decode(), r.stderr.decode().replace(d, "D")
def rows(s): return list(csv.reader(io.StringIO(s, newline="")))[1:]
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)

H2 = 'table t(id: u64, name: str) from "s.csv";\n'
SMALL = [
    ("LF", 'id,name\n1,"a\nb"\n2,plain\n3,"c\n\nd"\n4,""\n5,"x""y\nz"\n6,"p,\nq"\n'),
    ("CRLF", 'id,name\r\n1,"a\r\nb"\r\n2,plain\r\n3,"c\nd"\r\n'),
    ("no final newline", 'id,name\n1,"a\nb"\n2,"c\nd"'),
]
for label, text in SMALL:
    with open(f"{d}/s.csv", "w", newline="") as f: f.write(text)
    ref = list(csv.reader(io.StringIO(text, newline="")))[1:]
    for th in ("1", "2", "16"):
        rc, out, err = voo("t |> select(id, name);", th, H2)
        check(rc == 0 and rows(out) == ref, f"small {label}, {th} threads", err[:80])

ERR = [
    ("stray quote after a multi-line field", 'id,name\n1,"a\nb"\n2,x"y\n', "row 4: quote inside an unquoted field"),
    ("unterminated", 'id,name\n1,"abc\n2,x\n', "row 2: unterminated quoted field"),
    ("text after closing quote", 'id,name\n1,"a\nb"c\n', "row 2: text after a closing quote"),
]
for label, text, want in ERR:
    with open(f"{d}/s.csv", "w", newline="") as f: f.write(text)
    res = {th: voo("t |> agg(n: count());", th, H2) for th in ("1", "2", "16")}
    same = all(v == res["1"] for v in res.values())
    check(same and res["1"][0] == 1 and want in res["1"][2], f"error {label}", res["1"][2].strip()[:90])

N = 200_000
pool = ["plain", "a\nb", "x,\ny", 'say "hi"\nthere', "\n", "trail\n", "a\n\nb", "日本\n語", 'q""\n""q', "semi;colon", "one,two", "\nlead"]
df = pd.DataFrame({"id": np.arange(N, dtype=np.uint64), "name": rng.choice(pool, N), "v": rng.random(N)})
df.to_csv(f"{d}/t.csv", index=False)
raw = open(f"{d}/t.csv", newline="").read()
assert raw.count("\n") > N * 1.5, "test data does not contain enough embedded newlines"
H = 'table t(id: u64, name: str, v: f64) from "t.csv";\n'
con = duckdb.connect()
con.sql(f"create table t as select * from read_csv('{d}/t.csv', header=true, types={{'id':'UBIGINT','name':'VARCHAR','v':'DOUBLE'}})")
assert con.sql("select count(*) from t").fetchall()[0][0] == N
for th in ("1", "3", "16"):
    rc, out, err = voo("t |> agg(n: count());", th, H)
    check(rc == 0 and rows(out)[0][0] == str(N), f"large count, {th} threads", err[:80])
    rc, out, err = voo("t |> group(name) |> agg(n: count(), s: sum(v));", th, H)
    ref = con.sql("select name, count(*), sum(v) from t group by name order by name").fetchall()
    got = rows(out)
    ok = rc == 0 and len(got) == len(ref) == len(pool) and all(g[0] == r[0] and int(g[1]) == r[1] and abs(float(g[2]) - r[2]) < 1e-6 for g, r in zip(got, ref))
    check(ok, f"large group by multi-line name, {th} threads", err[:80])
    rc, out, err = voo("t |> sort(name, id) |> select(name, id) |> limit(3000);", th, H)
    ref = con.sql("select name, id from t order by name, id limit 3000").fetchall()
    got = rows(out)
    check(rc == 0 and [(g[0], int(g[1])) for g in got] == [(r[0], r[1]) for r in ref], f"large sort by multi-line name, {th} threads", err[:80])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
