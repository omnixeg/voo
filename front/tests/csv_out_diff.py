import csv, io, os, random, shutil, subprocess, sys, tempfile
BIN, OLD = sys.argv[1], sys.argv[2]
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
d = tempfile.mkdtemp(prefix="voo-co-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
N = 4000
STR = ["plain", "a,b", 'say "hi"', "two\nlines", "", "é日", "x", '"', ",", '""', "tab\there", " pad "]
FL = ["0.1", "-2.5", "1e21", "1e-7", "123456789.123456789", "-0.0", "NaN", "inf", "-inf", "3"]
nn = lambda p, f: None if rnd.random() < p else f()
rows = [(i, rnd.choice(STR), nn(.15, lambda: rnd.choice(FL) if rnd.random() < .5 else repr(round(rnd.uniform(-1e6, 1e6), rnd.randint(0, 6)))),
         nn(.15, lambda: rnd.randint(-10**12, 10**12)), nn(.15, lambda: rnd.choice([0, 1, 4294967295, rnd.randint(0, 4294967295)])),
         nn(.15, lambda: rnd.choice(["true", "false"]))) for i in range(N)]
with open(f"{d}/t.csv", "w", newline="", encoding="utf-8") as f:
    w = csv.writer(f, lineterminator="\n"); w.writerow(["id", "s", "v", "n", "u", "b"])
    for r in rows: w.writerow(["" if x is None else x for x in r])
DECL = 'table t(id: u64, s: str, v: f64, n: i64, u: u32, b: bool) from "t.csv";\n'
def run(binp, q, th="1"):
    with open(f"{d}/q.voo", "w") as fh: fh.write(DECL + q + "\n")
    if os.path.exists(f"{d}/o.csv"): os.remove(f"{d}/o.csv")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env["VOO_THREADS"] = th
    r = subprocess.run([binp, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    fb = open(f"{d}/o.csv", "rb").read() if os.path.exists(f"{d}/o.csv") else None
    return r.returncode, r.stdout, r.stderr.decode().replace(d, "D"), fb
QS = ["t |> select(id, s, v, n, u, b);", "t |> select(b, u, n, v, s, id);", "t |> filter(n > 0) |> select(s, v);", "t |> sort(s) |> select(s, id);",
      "t |> sort(v, id) |> select(v, u, b);", "t |> group(s) |> agg(c: count(), sn: sum(n), m: mean(u));", "t |> group(b) |> agg(c: count(), mx: max(u), mn: min(n));",
      "t |> select(s);", "t |> select(n);", "t |> select(v);", "t |> select(b);", "t |> limit(0) |> select(id);", "t |> filter(id < 0);",
      't |> mutate(w: n * 2, z: upper(s)) |> select(w, z, s);', "t |> select(id, s) |> write(\"o.csv\");", "t |> filter(n > 5) |> select(s, u) |> write(\"o.csv\");"]
wrote = 0
for k, q in enumerate(QS):
    for th in ("1", "16"):
        a = run(BIN, q, th); b = run(OLD, q, th)
        wrote += (b[3] is not None)
        check(a == b, f"q{k} equals the old binary (stdout, stderr, rc, written file), {th} threads", a[2][:70])
print("INFO runs where the old binary wrote o.csv:", wrote, "| queries with rc!=0 on old:", sum(run(OLD, q)[0] != 0 for q in QS))
nv = lambda x: "" if x is None else str(x)
rc, out, err, _ = run(BIN, "t |> select(id, s, n, u, b);")
buf = io.StringIO(); w = csv.writer(buf, lineterminator="\n"); w.writerow(["id", "s", "n", "u", "b"])
for r in rows: w.writerow([str(r[0]), r[1], nv(r[3]), nv(r[4]), nv(r[5])])
check(rc == 0 and out.decode() == buf.getvalue(), "oracle: select(id, s, n, u, b) equals Python csv.writer output (quotes, newlines, nulls)", err[:60])
rc, out, err, _ = run(BIN, "t |> filter(id < 0);")
check(rc == 0 and out.decode() == "id,s,v,n,u,b\n", "oracle: zero rows gives the header only", err[:60])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
