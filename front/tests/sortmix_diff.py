import csv, io, math, os, random, shutil, subprocess, sys, tempfile
BIN, OLD = sys.argv[1], sys.argv[2]
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
d = tempfile.mkdtemp(prefix="voo-sm-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
N = 100003
nn = lambda p, f: None if rnd.random() < p else f()
rows = [(i, "k%d" % rnd.randint(0, 30), nn(.15, lambda: rnd.randint(-5, 5)), nn(.15, lambda: round(rnd.uniform(-3, 3), 1))) for i in range(N)]
# The engine orders floats with a total order in which -0.0 sorts before 0.0, so the oracle must too.
fkey = lambda x: (x, math.copysign(1.0, x)) if isinstance(x, float) else x
with open(f"{d}/t.csv", "w", newline="") as f:
    w = csv.writer(f, lineterminator="\n"); w.writerow(["id", "s", "n", "v"])
    for r in rows: w.writerow(["" if x is None else x for x in r])
DECL = 'table t(id: u64, s: str, n: i64, v: f64) from "t.csv";\n'
def run(binp, q, th):
    with open(f"{d}/q.voo", "w") as fh: fh.write(DECL + q + "\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env["VOO_THREADS"] = th
    r = subprocess.run([binp, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout, r.stderr.decode().replace(d, "D")
col = {"id": 0, "s": 1, "n": 2, "v": 3}
def oracle(spec, limit):
    order = list(range(N))
    for c, desc in reversed(spec):
        ci = col[c]
        nonnull = sorted((i for i in order if rows[i][ci] is not None), key=lambda i: fkey(rows[i][ci]), reverse=desc)
        order = nonnull + [i for i in order if rows[i][ci] is None]
    return order[:limit] if limit else order
F, T = False, True
CASES = [("sort(s, desc(n))", [("s", F), ("n", T)], None), ("sort(desc(s), n)", [("s", T), ("n", F)], None),
         ("sort(asc(s), desc(v), id)", [("s", F), ("v", T), ("id", F)], None), ("sort(n, desc(s)) |> limit(50)", [("n", F), ("s", T)], 50),
         ("sort(desc(n), desc(v)) |> limit(100)", [("n", T), ("v", T)], 100), ("sort(asc(s), n, v, desc: true)", [("s", F), ("n", T), ("v", T)], None),
         ("sort(desc(v))", [("v", T)], None), ("sort(asc(n), desc: true)", [("n", F)], None), ("sort(s, n, desc(v), desc: false)", [("s", F), ("n", F), ("v", T)], None)]
def ids(out): return [r[0] for r in list(csv.reader(io.StringIO(out.decode(), newline="")))[1:]]
for q, spec, lim in CASES:
    want = [str(i) for i in oracle(spec, lim)]
    for th in ("1", "3", "8", "16"):
        rc, out, err = run(BIN, f"t |> {q} |> select(id);", th)
        check(rc == 0 and ids(out) == want, f"oracle: {q}, {th} threads", err[:60])
PLAIN = ["sort(s, n)", "sort(s, desc: true)", "sort(n, v, desc: true)", "sort(v) |> limit(30)", "sort(s, n, desc: true) |> limit(20)", "sort(id, desc: true)"]
for q in PLAIN:
    for th in ("1", "8"):
        a = run(BIN, f"t |> {q} |> select(id);", th); b = run(OLD, f"t |> {q} |> select(id);", th)
        check(a == b and a[0] == 0, f"unwrapped keys equal the old binary: {q}, {th} threads", a[2][:60])
print("INFO old binary on a mixed query rc:", run(OLD, "t |> sort(s, desc(n)) |> select(id);", "1")[0])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
