import csv, io, os, random, shutil, subprocess, sys, tempfile
BIN, OLD = sys.argv[1], sys.argv[2]
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
d = tempfile.mkdtemp(prefix="voo-sp-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
N = 100003
SPECIAL = ["a,b", 'say "hi"', "two\nlines", "", "é日", "x" * 40]
def s():
    r = rnd.random()
    if r < .9: return "key%d" % rnd.randint(0, 1999)
    return rnd.choice(SPECIAL)
nn = lambda p, f: None if rnd.random() < p else f()
rows = [(i, s(), nn(.15, lambda: rnd.randint(-50, 50)), nn(.15, lambda: round(rnd.uniform(-5, 5), 2))) for i in range(N)]
with open(f"{d}/t.csv", "w", newline="", encoding="utf-8") as f:
    w = csv.writer(f, lineterminator="\n"); w.writerow(["id", "s", "n", "v"])
    for r in rows: w.writerow(["" if x is None else x for x in r])
DECL = 'table t(id: u64, s: str, n: i64, v: f64) from "t.csv";\n'
def run(binp, q, th):
    with open(f"{d}/q.voo", "w") as fh: fh.write(DECL + q + "\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env["VOO_THREADS"] = th
    r = subprocess.run([binp, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout, r.stderr.decode().replace(d, "D")
QS = ["t |> sort(s) |> select(id);", "t |> sort(s, desc: true) |> select(id);", "t |> sort(s, n) |> select(id, n);", "t |> sort(n, s) |> select(id, s);",
      "t |> sort(v) |> select(id, v);", "t |> sort(v, id, desc: true) |> select(id);", "t |> sort(s) |> select(id, s, n, v) |> limit(30000);",
      "t |> sort(s, v) |> limit(20000) |> select(id);", "t |> filter(n > 0) |> sort(s, n) |> select(id);"]
for k, q in enumerate(QS):
    for th in ("2", "3", "5", "8", "16"):
        a = run(BIN, q, th); b = run(OLD, q, th)
        check(a == b and a[0] == 0, f"q{k} equals the old binary and succeeds, {th} threads", a[2][:70])
def ids(out): return [r[0] for r in list(csv.reader(io.StringIO(out.decode(), newline="")))[1:]]
want_asc = [str(i) for i in sorted(range(N), key=lambda i: rows[i][1])]
want_desc = [str(i) for i in sorted(range(N), key=lambda i: rows[i][1], reverse=True)]
want_two = [str(i) for i in sorted(range(N), key=lambda i: (rows[i][1], rows[i][2] is None, rows[i][2] or 0))]
for th in ("1", "3", "8", "16"):
    rc, out, err = run(BIN, QS[0], th); check(rc == 0 and ids(out) == want_asc, f"oracle: sort(s) stable order, {th} threads", err[:60])
    rc, out, err = run(BIN, QS[1], th); check(rc == 0 and ids(out) == want_desc, f"oracle: sort(s desc) keeps row order on ties, {th} threads", err[:60])
    rc, out, err = run(BIN, "t |> sort(s, n) |> select(id);", th); check(rc == 0 and ids(out) == want_two, f"oracle: sort(s, n) with nulls last, {th} threads", err[:60])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
