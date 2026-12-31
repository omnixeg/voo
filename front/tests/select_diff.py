import csv, io, os, random, shutil, subprocess, sys, tempfile
BIN, OLD = sys.argv[1], sys.argv[2]
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
d = tempfile.mkdtemp(prefix="voo-sel-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
N = 5000
STR = ["plain", "a,b", 'say "hi"', "two\nlines", "", "é日", "x"]
rows = [(i, rnd.choice(STR), None if rnd.random() < .15 else round(rnd.uniform(-5, 5), 3), None if rnd.random() < .15 else rnd.randint(-9, 9)) for i in range(N)]
with open(f"{d}/t.csv", "w", newline="", encoding="utf-8") as f:
    w = csv.writer(f, lineterminator="\n"); w.writerow(["id", "s", "v", "n"])
    for r in rows: w.writerow(["" if x is None else x for x in r])
DECL = 'table t(id: u64, s: str, v: f64, n: i64) from "t.csv";\n'
def run(binp, q, th="1"):
    with open(f"{d}/q.voo", "w") as fh: fh.write(DECL + q + "\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env["VOO_THREADS"] = th
    r = subprocess.run([binp, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout.decode(), r.stderr.decode().replace(d, "D")
QS = ["t |> select(id);", "t |> select(s, id, n);", "t |> select(n, s);", "t |> select(v, n, s, id);", "t |> select(id, id);", "t |> select(s, n, s);",
      "t |> select(n, n, n);", "t |> filter(id > 100) |> select(s, v);", "t |> sort(n, id) |> select(s, n, id) |> limit(50);",
      "t |> select(s, n) |> filter(n > 0) |> select(n);", "t |> select(s, v, n) |> select(n, s);", "t |> select(id, s) |> group(s) |> agg(c: count());",
      "t |> mutate(m: n * 2) |> select(m, s, n);", "t |> select(n, v) |> agg(sn: sum(n), sv: sum(v));",
      "t |> select(n, id, n);", "t |> select(v, s, v);", "t |> select(n, s, v, n);"]
for k, q in enumerate(QS):
    for th in ("1", "16"):
        a = run(BIN, q, th); b = run(OLD, q, th)
        check(a == b, f"select q{k} equals the old binary, {th} threads", a[2][:60])
def parse(out): return list(csv.reader(io.StringIO(out, newline="")))[1:]
rc, out, err = run(BIN, "t |> select(s, id, n);")
want = [[r[1], str(r[0]), "" if r[3] is None else str(r[3])] for r in rows]
check(rc == 0 and parse(out) == want, "oracle: select(s, id, n) values in the requested order, nulls kept", err[:60])
rc, out, err = run(BIN, "t |> select(n, s);")
check(rc == 0 and parse(out) == [["" if r[3] is None else str(r[3]), r[1]] for r in rows], "oracle: select(n, s)", err[:60])
rc, out, err = run(BIN, "t |> select(n, id, n);")
nv = lambda r: "" if r[3] is None else str(r[3])
check(rc == 0 and parse(out) == [[nv(r), str(r[0]), nv(r)] for r in rows], "oracle: select(n, id, n) keeps nulls in both copies of n", err[:60])
rc, out, err = run(BIN, "t |> select(id, id);")
print("INFO select(id, id) rc=%s %s" % (rc, (out.split("\n")[0] if rc == 0 else err.strip()[:70])))
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
