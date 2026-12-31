import csv, io, os, random, shutil, subprocess, sys, tempfile
BIN, OLD = sys.argv[1], sys.argv[2]
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
d = tempfile.mkdtemp(prefix="voo-rn-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
N = 20000
FL = ["0.1", "-2.5", "1e21", "1e-7", "-0.0", "0.0", "NaN", "inf", "-inf", "3", "123456.789"]
LO = -1000
def col_d(): return rnd.choice([LO, LO + 4294967295, rnd.randint(LO, LO + 4294967295)])
def col_e(): return rnd.choice([LO, LO + 4294967296, rnd.randint(LO, LO + 4294967296)])
rows = [(i, rnd.randint(0, 999), rnd.randint(-500_000_000, 500_000_000), rnd.randint(-2**62, 2**62), col_d(), col_e(),
         rnd.choice([0, 1, 4294967295, rnd.randint(0, 4294967295)]), rnd.choice([0, 2**40, rnd.randint(0, 2**40)]), rnd.choice(FL), 7) for i in range(N)]
NAMES = ["id", "a", "b", "c", "d", "e", "u", "w", "f", "z"]
with open(f"{d}/t.csv", "w", newline="") as f:
    w = csv.writer(f, lineterminator="\n"); w.writerow(NAMES)
    for r in rows: w.writerow(r)
with open(f"{d}/one.csv", "w") as f: f.write("id,a,b,c,d,e,u,w,f,z\n5,1,2,3,4,5,6,7,0.5,7\n")
with open(f"{d}/zero.csv", "w") as f: f.write("id,a,b,c,d,e,u,w,f,z\n")
DECL = 'table t(id: u64, a: i64, b: i64, c: i64, d: i64, e: i64, u: u32, w: u64, f: f64, z: i64) from "%s.csv";\n'
def run(binp, q, th, tab="t"):
    with open(f"{d}/q.voo", "w") as fh: fh.write(DECL % tab + q + "\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env["VOO_THREADS"] = th
    r = subprocess.run([binp, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout, r.stderr.decode().replace(d, "D")
for col in NAMES[1:]:
    for desc in ("", ", desc: true"):
        for th in ("1", "8"):
            q = f"t |> sort({col}{desc}) |> select(id, {col});"
            a = run(BIN, q, th); b = run(OLD, q, th)
            check(a == b and a[0] == 0, f"sort({col}{desc}) equals the old binary, {th} threads", a[2][:60])
for tab in ("one", "zero"):
    for col in ("a", "f"):
        q = f"t |> sort({col}) |> select(id);"
        a = run(BIN, q, "1", tab); b = run(OLD, q, "1", tab)
        check(a == b and a[0] == 0, f"{tab}-row table sort({col}) equals the old binary", a[2][:60])
def ids(out): return [r[0] for r in list(csv.reader(io.StringIO(out.decode(), newline="")))[1:]]
for ci, col in enumerate(NAMES):
    if col in ("id", "f"): continue
    vals = [r[ci] for r in rows]
    asc = [str(i) for i in sorted(range(N), key=lambda i: vals[i])]
    desc = [str(i) for i in sorted(range(N), key=lambda i: -vals[i])]
    rc, out, err = run(BIN, f"t |> sort({col}) |> select(id);", "1")
    check(rc == 0 and ids(out) == asc, f"oracle: sort({col}) stable ascending order", err[:60])
    rc, out, err = run(BIN, f"t |> sort({col}, desc: true) |> select(id);", "1")
    check(rc == 0 and ids(out) == desc, f"oracle: sort({col} desc) keeps row order on ties", err[:60])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
