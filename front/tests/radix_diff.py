import os, random, shutil, subprocess, sys, tempfile
BIN = sys.argv[1]
rnd = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
d = tempfile.mkdtemp(prefix="voo-rd-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
def run(decl, q):
    with open(f"{d}/q.voo", "w") as f: f.write(decl + q + "\n")
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, cwd=d)
    return r.returncode, r.stdout.decode(), r.stderr.decode()
N = 50_000
I64MIN, I64MAX = -2**63, 2**63 - 1
cols = {
    "a": ("i64", lambda: rnd.randint(0, 1000)),
    "b": ("i64", lambda: 4611686018427387904 + rnd.randint(0, 3_000_000)),
    "c": ("i64", lambda: rnd.randint(-10**9, 10**9)),
    "d": ("u64", lambda: 2**64 - 1 - rnd.randint(0, 100_000)),
    "e": ("u32", lambda: rnd.randint(0, 2**32 - 1)),
    "f": ("f64", lambda: 100 + rnd.random()),
    "g": ("i64", lambda: 7),
    "h": ("i64", lambda: rnd.choice([I64MIN, I64MAX, 0, -1, 1, rnd.randint(-5, 5)])),
    "m": ("i64", lambda: rnd.choice([-2**40, 2**40]) + rnd.randint(0, 3)),
}
data = {k: [gen() for _ in range(N)] for k, (_, gen) in cols.items()}
with open(f"{d}/t.csv", "w") as f:
    f.write("id," + ",".join(cols) + "\n")
    for i in range(N):
        f.write(str(i) + "," + ",".join(repr(data[k][i]) for k in cols) + "\n")
decl = "table t(id: u64, " + ", ".join(f"{k}: {ty}" for k, (ty, _) in cols.items()) + ') from "t.csv";\n'
for k in cols:
    for desc in (False, True):
        rc, out, err = run(decl, f"t |> sort({k}{', desc: true' if desc else ''}) |> select(id);")
        got = [int(x) for x in out.split("\n")[1:] if x] if rc == 0 else None
        v = data[k]
        want = sorted(range(N), key=lambda i: ((-v[i]) if desc else v[i], i))
        check(got == want, f"oracle: sort({k}{' desc' if desc else ''})", err[:60])
for n, vals in ((1, [5]), (2, [9, -9]), (3, [4, 4, 4]), (2, [I64MAX, I64MIN])):
    with open(f"{d}/s.csv", "w") as f:
        f.write("id,a\n" + "".join(f"{i},{x}\n" for i, x in enumerate(vals)))
    rc, out, err = run('table t(id: u64, a: i64) from "s.csv";\n', "t |> sort(a) |> select(id);")
    got = [int(x) for x in out.split("\n")[1:] if x]
    check(rc == 0 and got == sorted(range(n), key=lambda i: (vals[i], i)), f"tiny sort n={n} {vals}")
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
