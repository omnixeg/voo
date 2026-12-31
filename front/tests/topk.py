import os, random, shutil, subprocess, sys, tempfile
BIN = sys.argv[1]
PER = int(sys.argv[2]) if len(sys.argv) > 2 else 60
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
N = 20_000
d = tempfile.mkdtemp(prefix="voo-tk-", dir=os.path.expanduser("~/.cache"))
S = ["alpha", "beta", "gamma", "delta", "", "é", "日本"]
with open(f"{d}/t.csv", "w", encoding="utf-8") as f:
    f.write("id,a,f,u,s,g,w\n")
    for i in range(N):
        a = "" if rnd.random() < 0.08 else str(rnd.randint(-4, 4))
        fv = "" if rnd.random() < 0.08 else rnd.choice(["0", "-0", "1.5", "-1.5", "2", "NaN", "inf", "-inf", "3.25", "0.1"])
        gv = rnd.choice(["0", "-0", "1.5", "-1.5", "2", "NaN", "inf", "-inf", "3.25", "0.1", "1e308", "-1e-300"])
        wv = rnd.choice(["0", "1", "-1", "2", "-2", "9223372036854775807", "-9223372036854775808", "4611686018427387904"])
        f.write(f"{i},{a},{fv},{rnd.randint(0, 6)},{rnd.choice(S)},{gv},{wv}\n")
H = 'table t(id: u64, a: i64, f: f64, u: u32, s: str, g: f64, w: i64) from "t.csv";\n'
COLS = ["a", "f", "u", "s", "g", "w", "id"]
LIMITS = [0, 1, 2, 7, 100, 1000, 2499, 2500, 2501, 5000, 20000, 30000]
def q():
    keys = rnd.sample(COLS[:6], 1 if rnd.random() < 0.5 else rnd.randint(2, 3))
    if rnd.random() < 0.15: keys.append("id")
    desc = ", desc: true" if rnd.random() < 0.5 else ""
    pre = rnd.choice(["", "filter(u < 5) |> ", "filter(a > -3 or is_null(a)) |> "])
    return f"t |> {pre}sort({', '.join(keys)}{desc}) |> limit({rnd.choice(LIMITS)}) |> select(id, a, f, s, g, w);"
def run(query, extra):
    with open(f"{d}/q.voo", "w") as fh: fh.write(H + query + "\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env.update(extra)
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout, r.stderr.replace(d.encode(), b"D")
bad = 0; shown = 0
for cat in range(PER):
    pass
mism = []
nonempty = 0
for _ in range(PER * 4):
    query = q()
    ref = run(query, {"VOO_NO_TOPK": "1", "VOO_THREADS": "1"})
    for extra in ({"VOO_THREADS": "1"}, {"VOO_THREADS": "16"}):
        got = run(query, extra)
        if got != ref: mism.append((query, extra))
    nonempty += ref[0] == 0 and ref[1].count(b"\n") > 1
bad = len(mism)
print("PASS" if not bad else "FAIL", f"{PER * 4} random sort+limit queries x 2 thread settings vs full sort: mismatches={bad}, queries with output rows={nonempty}", flush=True)
for query, extra in mism[:3]: print("   ", query, extra)
# fixed edge cases against the full-sort path
EDGE = [
    "t |> sort(a) |> limit(0);",
    "t |> sort(a, id) |> limit(1) |> select(id);",
    "t |> filter(u > 100) |> sort(a) |> limit(5);",
    "t |> sort(f, desc: true) |> limit(50) |> select(id, f);",
    "t |> sort(s, a) |> limit(10) |> select(id, s, a);",
    "t |> sort(a) |> limit(100) |> agg(n: count(), s: sum(a));",
    "t |> sort(g) |> limit(40) |> select(id, g);",
    "t |> sort(g, desc: true) |> limit(40) |> select(id, g);",
    "t |> sort(w) |> limit(25) |> select(id, w);",
    "t |> sort(w, desc: true) |> limit(25) |> select(id, w);",
    "t |> sort(u) |> limit(3) |> select(id, u);",
]
for query in EDGE:
    ref = run(query, {"VOO_NO_TOPK": "1"}); got = run(query, {})
    ok = ref == got and ref[0] == 0
    bad += not ok
    print("PASS" if ok else "FAIL", "edge:", query, "" if ok else (got[2][:80], ref[2][:80]), flush=True)
# independent oracle for single numeric keys: plain Python stable order, no shared code with the engine's key encoding
rows_ = [l.rstrip("\n").split(",") for l in open(f"{d}/t.csv", encoding="utf-8")][1:]
W = [int(r[6]) for r in rows_]; U = [int(r[3]) for r in rows_]
for col, vals in (("w", W), ("u", U)):
    for desc in (False, True):
        for k in (1, 10, 100, 2000, 2501, 5000):
            qq = f"t |> sort({col}{', desc: true' if desc else ''}) |> limit({k}) |> select(id);"
            rc, out, err = run(qq, {})
            got = [int(x) for x in out.decode().split("\n")[1:] if x]
            want = sorted(range(len(vals)), key=lambda i: ((-vals[i]) if desc else vals[i], i))[:k]
            ok = rc == 0 and got == want
            bad += not ok
            print("PASS" if ok else "FAIL", f"oracle: sort({col}{' desc' if desc else ''}) limit {k}", flush=True)
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
