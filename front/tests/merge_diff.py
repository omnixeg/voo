import csv, io, os, random, shutil, subprocess, sys, tempfile
BIN, OLD = sys.argv[1], sys.argv[2]
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
d = tempfile.mkdtemp(prefix="voo-mg-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
N = 30011
STR = ["plain", "a,b", 'say "hi"', "two\nlines", "", "é日", "x" * 50, "k"]
nn = lambda p, f: None if rnd.random() < p else f()
rows = [(i, rnd.choice(STR), nn(.2, lambda: rnd.randint(-10**9, 10**9)), nn(.2, lambda: rnd.randint(0, 4294967295)),
         nn(.2, lambda: round(rnd.uniform(-1e4, 1e4), 3)), nn(.2, lambda: rnd.choice(["true", "false"])), nn(.2, lambda: rnd.randint(0, 10**15))) for i in range(N)]
with open(f"{d}/t.csv", "w", newline="", encoding="utf-8") as f:
    w = csv.writer(f, lineterminator="\n"); w.writerow(["id", "s", "n", "u", "v", "b", "w"])
    for r in rows: w.writerow(["" if x is None else x for x in r])
DECL = 'table t(id: u64, s: str, n: i64, u: u32, v: f64, b: bool, w: u64) from "t.csv";\n'
def run(binp, q, th):
    with open(f"{d}/q.voo", "w") as fh: fh.write(DECL + q + "\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env["VOO_THREADS"] = th
    r = subprocess.run([binp, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout, r.stderr.decode().replace(d, "D")
QS = ["t |> select(id, s, n, u, v, b, w);", "t |> select(w, b, v, u, n, s, id);", "t |> filter(n > 0) |> select(s, n, v);",
      "t |> group(b) |> agg(c: count(), sn: sum(n), mu: max(u));", "t |> select(s);", "t |> select(v, b);"]
THS = ("2", "3", "5", "8", "16")
for k, q in enumerate(QS):
    for th in THS:
        a = run(BIN, q, th); b = run(OLD, q, th)
        check(a == b and a[0] == 0, f"q{k} equals the old binary and succeeds, {th} threads", a[2][:70])
nv = lambda x: "" if x is None else str(x)
def parse(out): return list(csv.reader(io.StringIO(out.decode(), newline="")))[1:]
want = [[str(r[0]), r[1], nv(r[2]), nv(r[3]), nv(r[5]), nv(r[6])] for r in rows]
for th in ("1",) + THS:
    rc, out, err = run(BIN, "t |> select(id, s, n, u, b, w);", th)
    check(rc == 0 and parse(out) == want, f"oracle: rows, strings, nulls and values in order, {th} threads", err[:60])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
