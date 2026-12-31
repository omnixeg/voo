import csv, io, os, random, shutil, subprocess, sys, tempfile
BIN, OLD = sys.argv[1], sys.argv[2]
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
d = tempfile.mkdtemp(prefix="voo-ar-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
N = 300000
LONG = "".join(rnd.choice("abcdefghij é日") for _ in range(3000))
PLAIN = ["", "a", "é日本", "x" * 40, "k"]
SPECIAL = ["a,b", 'say "hi"', "two\nlines", ",", '""']
def plain_s():
    r = rnd.random()
    if r < .6: return "key%d" % rnd.randint(0, 5000)
    if r < .99: return rnd.choice(PLAIN)
    return LONG
rp = [(i, plain_s(), rnd.randint(-1000, 1000)) for i in range(N)]
rq = [(i, rnd.choice(SPECIAL) if rnd.random() < .2 else plain_s(), rnd.randint(-1000, 1000)) for i in range(N)]
for name, rows in (("tp", rp), ("tq", rq)):
    with open(f"{d}/{name}.csv", "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f, lineterminator="\n"); w.writerow(["id", "s", "n"])
        for r in rows: w.writerow(r)
def run(binp, t, q, th="1"):
    with open(f"{d}/q.voo", "w") as fh: fh.write(f'table {t}(id: u64, s: str, n: i64) from "{t}.csv";\n{q}\n')
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env["VOO_THREADS"] = th
    r = subprocess.run([binp, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout, r.stderr.decode().replace(d, "D")
QS = ["{t} |> group(s) |> agg(c: count(), sn: sum(n)) |> sort(s);", "{t} |> sort(s) |> select(id, s) |> limit(2000);",
      "{t} |> sort(s, id) |> select(id) |> limit(100000);", '{t} |> filter(contains(s, "ab")) |> select(id, s);',
      "{t} |> filter(n > 0) |> select(id, s);", "{t} |> limit(5000) |> select(s, id);", "{t} |> select(s, n, s);",
      "{t} |> mutate(u: upper(s)) |> select(u, id) |> limit(3000);", "{t} |> sort(s, desc: true) |> select(id, s) |> limit(500);"]
for t in ("tp", "tq"):
    for k, q in enumerate(QS):
        for th in ("1", "16"):
            a = run(BIN, t, q.format(t=t), th); b = run(OLD, t, q.format(t=t), th)
            check(a == b and a[0] == 0, f"{t} q{k} equals the old binary and succeeds, {th} threads", a[2][:70])
def parse(out): return list(csv.reader(io.StringIO(out.decode(), newline="")))[1:]
for th in ("1", "16"):
    rc, out, err = run(BIN, "tp", "tp |> group(s) |> agg(c: count(), sn: sum(n));", th)
    want = {}
    for r in rp:
        c, s = want.get(r[1], (0, 0)); want[r[1]] = (c + 1, s + r[2])
    got = {r[0]: (int(r[1]), int(r[2])) for r in parse(out)} if rc == 0 else None
    check(got == want, f"oracle: group counts and sums by string, {th} threads", err[:60])
rc, out, err = run(BIN, "tp", "tp |> sort(s, id) |> select(id) |> limit(100000);")
check(rc == 0 and [r[0] for r in parse(out)] == [str(r[0]) for r in sorted(rp, key=lambda r: (r[1], r[0]))][:100000], "oracle: sort(s, id) order (byte order of UTF-8)", err[:60])
for t, rows in (("tp", rp), ("tq", rq)):
    for th in ("1", "16"):
        rc, out, err = run(BIN, t, f"{t} |> select(id, s);", th)
        check(rc == 0 and parse(out) == [[str(r[0]), r[1]] for r in rows], f"oracle: {t} strings round-trip in row order, {th} threads", err[:60])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
