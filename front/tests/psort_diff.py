import os, random, shutil, subprocess, sys, tempfile
BIN = sys.argv[1]
rnd = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
d = tempfile.mkdtemp(prefix="voo-ps-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
def run(decl, q, extra):
    with open(f"{d}/q.voo", "w") as fh: fh.write(decl + q + "\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env.update(extra)
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout.decode(), r.stderr.decode()
I64MIN, I64MAX = -2**63, 2**63 - 1
FS = [-1.5, 0.0, 2.25, 100.5, 3.75]
def gen(n):
    cols = {
        "a": [rnd.randint(0, 20) for _ in range(n)],
        "c": [rnd.randint(-10**9, 10**9) for _ in range(n)],
        "h": [rnd.choice([I64MIN, I64MAX, 0, -1, 1, rnd.randint(-5, 5)]) for _ in range(n)],
        "u": [rnd.randint(0, 50) for _ in range(n)],
        "f": [rnd.choice(FS) if rnd.random() < .5 else round(rnd.uniform(-5, 5), 3) + 0.0 for _ in range(n)],
        "w": [2**64 - 1 - rnd.randint(0, 100_000) for _ in range(n)],
    }
    with open(f"{d}/t.csv", "w") as f:
        f.write("id," + ",".join(cols) + "\n")
        for i in range(n): f.write(str(i) + "," + ",".join(repr(cols[k][i]) for k in cols) + "\n")
    return cols
DECL = 'table t(id: u64, a: i64, c: i64, h: i64, u: u32, f: f64, w: u64) from "t.csv";\n'
def oracle(v, desc): return sorted(range(len(v)), key=lambda i: ((-v[i]) if desc else v[i], i))
def sort_ids(col, desc, extra):
    rc, out, err = run(DECL, f"t |> sort({col}{', desc: true' if desc else ''}) |> select(id);", extra)
    return [int(x) for x in out.split("\n")[1:] if x] if rc == 0 else None
N = 100_000
cols = gen(N)
for col, v in cols.items():
    for desc in (False, True):
        want = oracle(v, desc)
        for th in ("1", "2", "3", "5", "6", "7", "8"):
            got = sort_ids(col, desc, {"VOO_PSORT_MIN": "1000", "VOO_THREADS": th})
            check(got == want, f"oracle: sort({col}{' desc' if desc else ''}), {th} threads, parallel sort forced")
for n in (1, 2, 3, 5, 9):
    c2 = gen(n)
    for th in ("2", "8"):
        got = sort_ids("a", False, {"VOO_PSORT_MIN": "1", "VOO_THREADS": th})
        check(got == oracle(c2["a"], False), f"tiny table n={n}, {th} threads")
N2 = 300_000
c3 = gen(N2)
for col in ("c", "a"):
    got = sort_ids(col, False, {})
    check(got == oracle(c3[col], False), f"default threshold and thread count, {N2} rows, sort({col})")
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
