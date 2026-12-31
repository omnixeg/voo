import collections, csv, io, os, random, shutil, subprocess, sys, tempfile
BIN = sys.argv[1]
rnd = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
d = tempfile.mkdtemp(prefix="voo-ss-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
DECL = 'table t(id: u64, s: str) from "t.csv";\n'
def run(q, extra=None):
    with open(f"{d}/q.voo", "w") as fh: fh.write(DECL + q + "\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}
    env.update(extra or {})
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout.decode(), r.stderr.decode()
ALPHA = ["a", "b", "ab", "é", "日本", "😀", " ", ",", '"', "\n", "x", "Z", "0", "ab", "abc"]
def rnd_str():
    k = rnd.random()
    if k < 0.1: return ""
    if k < 0.4: return rnd.choice(["a", "ab", "abc", "abd", "b", "ba", "a ", " a", "é", "e", "日", "日本"])
    return "".join(rnd.choice(ALPHA) for _ in range(rnd.randint(1, 12)))
def write(S):
    with open(f"{d}/t.csv", "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f, lineterminator="\n"); w.writerow(["id", "s"])
        for i, s in enumerate(S): w.writerow([i, s])
def ids(out): return [int(x) for x in out.split("\n")[1:] if x]
def sets():
    yield "mixed 60000 rows", [rnd_str() for _ in range(60_000)]
    yield "near-unique 20000 rows", [f"{rnd.randint(0, 10**9):09d}-{rnd_str()}" for _ in range(20_000)]
    yield "all equal 5000 rows", ["same"] * 5000
    yield "few values 30000 rows", [rnd.choice(["", "a", "b", "ab", "ba", "é"]) for _ in range(30_000)]
    for n in (1, 2, 3): yield f"tiny n={n}", [rnd_str() for _ in range(n)]
for name, S in sets():
    write(S); n = len(S)
    asc = sorted(range(n), key=lambda i: S[i]); desc = sorted(range(n), key=lambda i: S[i], reverse=True)
    for th in ("1", "16"):
        rc, out, err = run("t |> sort(s) |> select(id);", {"VOO_THREADS": th})
        check(rc == 0 and ids(out) == asc, f"oracle: sort(s), {name}, {th} threads", err[:60])
    rc, out, err = run("t |> sort(s, desc: true) |> select(id);")
    check(rc == 0 and ids(out) == desc, f"oracle: sort(s desc), {name}", err[:60])
    a = run("t |> sort(s) |> select(id);"); b = run("t |> sort(s) |> select(id);", {"VOO_NO_STRRANK": "1"})
    check(a == b and a[0] == 0, f"rank sort equals the comparison sort: {name}")
    rc, out, err = run("t |> sort(s, id) |> select(id);")
    check(rc == 0 and ids(out) == asc, f"oracle: sort(s, id) (generic path), {name}", err[:60])
    cnt = collections.Counter(S)
    rc, out, err = run("t |> group(s) |> agg(n: count());")
    got = [(r[0], int(r[1])) for r in list(csv.reader(io.StringIO(out, newline="")))[1:]] if rc == 0 else None
    check(got == sorted(cnt.items()), f"oracle: group(s) keys and counts, {name} ({len(cnt)} groups)", err[:60])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
