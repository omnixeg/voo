import csv, io, os, random, shutil, subprocess, sys, tempfile
BIN, OLD = sys.argv[1], sys.argv[2]
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
d = tempfile.mkdtemp(prefix="voo-mv-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
N = 5000
STR = ["plain", "pa,b", 'say "hi"', "two\nlines", "é日", "x", "pear", "apple", "Apple", "zz"]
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
dd = lambda c: f"{c}, desc: true"
QS = ["t |> sort(s);", f"t |> sort({dd('s')});", "t |> sort(n, s);", "t |> sort(v, id, desc: true);", "t |> sort(s) |> limit(50);",
      "t |> sort(s) |> limit(7000);", "t |> sort(n) |> select(s, n) |> limit(100);", "t |> filter(n > 0);", 't |> filter(starts_with(s, "p"));',
      "t |> filter(n > 0) |> sort(s);", "t |> filter(id > 100) |> limit(10);", "t |> limit(10);", "t |> limit(100000);",
      "t |> sort(s) |> filter(n > 0) |> select(s, n);", "t |> sort(s, id) |> limit(10);", "t |> group(s) |> agg(c: count()) |> sort(c, s);",
      "t |> filter(n > 0) |> limit(3);", "t |> sort(s) |> select(v, s) |> limit(2000);", f"t |> filter(n < 3) |> sort({dd('s')}) |> limit(25);",
      "t |> sort(n) |> limit(5000);"]
for k, q in enumerate(QS):
    for th in ("1", "16"):
        a = run(BIN, q, th); b = run(OLD, q, th)
        check(a == b and a[0] == 0, f"q{k} equals the old binary and succeeds, {th} threads", a[2][:70])
def parse(out): return list(csv.reader(io.StringIO(out, newline="")))[1:]
nv = lambda x: "" if x is None else str(x)
rc, out, err = run(BIN, "t |> sort(s) |> select(id, s);")
check(rc == 0 and parse(out) == [[str(r[0]), r[1]] for r in sorted(rows, key=lambda r: r[1])], "oracle: sort(s) order and values", err[:60])
rc, out, err = run(BIN, "t |> filter(n > 0) |> select(id, n, s);")
check(rc == 0 and parse(out) == [[str(r[0]), nv(r[3]), r[1]] for r in rows if r[3] is not None and r[3] > 0], "oracle: filter(n > 0) values", err[:60])
rc, out, err = run(BIN, "t |> limit(10) |> select(id, s, v);")
check(rc == 0 and parse(out) == [[str(r[0]), r[1], nv(r[2])] for r in rows[:10]], "oracle: limit(10) values and nulls", err[:60])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
