import csv, io, os, random, shutil, subprocess, sys, tempfile
from collections import Counter
BIN, OLD = sys.argv[1], sys.argv[2]
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
d = tempfile.mkdtemp(prefix="voo-hs-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
N = 200000
def key():
    r = rnd.random()
    if r < .35: return "commonprefix-%06d" % rnd.randint(0, 99999)
    if r < .50: return "x" * rnd.randint(0, 40)
    if r < .65: return "abcdefgh" + rnd.choice("abcdefghijklmnop")
    if r < .75: return "é" * rnd.randint(1, 6) + rnd.choice(["", "z", "日"])
    if r < .85: return rnd.choice(["", "a", "ab"]) + "q" * rnd.choice([8, 16, 24])
    if r < .93: return "k%d" % rnd.randint(0, 50)
    return "a,b" if rnd.random() < .5 else 'say "hi"'
rows = [(i, key(), rnd.randint(-1000, 1000), i % 3) for i in range(N)]
with open(f"{d}/t.csv", "w", newline="", encoding="utf-8") as f:
    w = csv.writer(f, lineterminator="\n"); w.writerow(["id", "s", "n", "g"])
    for r in rows: w.writerow(r)
def run(binp, q, th="1"):
    with open(f"{d}/q.voo", "w") as fh: fh.write(f'table t(id: u64, s: str, n: i64, g: i64) from "t.csv";\n{q}\n')
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env["VOO_THREADS"] = th
    r = subprocess.run([binp, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout, r.stderr.decode().replace(d, "D")
QS = ["t |> group(s) |> agg(c: count(), sn: sum(n)) |> sort(s);", "t |> group(s) |> agg(c: count(), mx: max(n), mn: min(n));",
      "t |> group(s, g) |> agg(c: count()) |> sort(s, g);", "t |> filter(n > 0) |> group(s) |> agg(c: count());",
      "t |> group(s) |> agg(c: count()) |> sort(c, s) |> limit(20);"]
for k, q in enumerate(QS):
    for th in ("1", "16"):
        a = run(BIN, q, th); b = run(OLD, q, th)
        check(a == b, f"q{k} equals the old binary, {th} threads", a[2][:70])
    print("INFO q%d rc old/new:" % k, run(OLD, q)[0], run(BIN, q)[0])
def parse(out): return list(csv.reader(io.StringIO(out.decode(), newline="")))[1:]
for th in ("1", "16"):
    rc, out, err = run(BIN, QS[0], th)
    want = {}
    for r in rows:
        c, s = want.get(r[1], (0, 0)); want[r[1]] = (c + 1, s + r[2])
    got = {r[0]: (int(r[1]), int(r[2])) for r in parse(out)} if rc == 0 else None
    check(got == want and rc == 0 and len(parse(out)) == len(want), f"oracle: counts and sums per distinct key, {th} threads ({len(want)} keys)", err[:60])
    check(rc == 0 and [r[0] for r in parse(out)] == sorted(want), f"oracle: groups come out sorted by key bytes, {th} threads", err[:60])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
