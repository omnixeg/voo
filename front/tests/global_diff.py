import csv, io, os, random, shutil, subprocess, sys, tempfile
BIN = sys.argv[1]
rnd = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
d = tempfile.mkdtemp(prefix="voo-gl-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
def run(decl, q, extra):
    with open(f"{d}/q.voo", "w") as fh: fh.write(decl + q + "\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env.update(extra)
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout, r.stderr.replace(d.encode(), b"D")
N = 20_000
def mk(name, wild):
    rows = ["i,f,u,b,s"]
    for _ in range(N):
        i = "" if rnd.random() < .1 else (rnd.choice(["9223372036854775807", "-9223372036854775808", "4611686018427387904"]) if wild and rnd.random() < .1 else str(rnd.randint(-1000, 1000)))
        f = "" if rnd.random() < .1 else (rnd.choice(["NaN", "inf", "-inf", "1e308", "-0"]) if wild and rnd.random() < .15 else f"{rnd.uniform(-50, 50):.4f}")
        rows.append(",".join([i, f, str(rnd.randint(0, 4294967295 if wild else 100)), rnd.choice(["true", "false"]), rnd.choice(["a", "b", "c"])]))
    open(f"{d}/{name}.csv", "w").write("\n".join(rows) + "\n")
    return rows
QS = [
    "t |> agg(n: count());",
    "t |> agg(n: count(), si: sum(i), mi: min(i), ma: max(i));",
    "t |> agg(sf: sum(f), af: mean(f), lo: min(f), hi: max(f));",
    "t |> agg(c: corr(f, u));",
    "t |> agg(su: sum(u), mu: mean(u));",
    "t |> filter(u < 50) |> agg(n: count(), si: sum(i));",
    "t |> filter(u < 0) |> agg(n: count());",
    "t |> mutate(k: coalesce(i, 0) * 2) |> agg(s2: sum(k), n: count());",
    "t |> agg(n: count(), x: sum(len(s)));",
    "t |> select(i) |> agg(n: count());",
]
tame = None
for name, wild in (("tame", False), ("wild", True)):
    rows = mk(name, wild)
    if not wild: tame = rows
    decl = f'table t(i: i64, f: f64, u: u32, b: bool, s: str) from "{name}.csv";\n'
    for k, q in enumerate(QS):
        ref = run(decl, q, {"VOO_NO_GLOBAL_FAST": "1", "VOO_THREADS": "1"})
        for th in ("1", "16"):
            got = run(decl, q, {"VOO_THREADS": th})
            check(got == ref, f"{name} q{k} fast vs counting-sort path, {th} threads", f"rc={got[0]} {got[2][:50]!r}")
# independent oracle on the tame data: plain Python
decl = 'table t(i: i64, f: f64, u: u32, b: bool, s: str) from "tame.csv";\n'
iv = [int(r.split(",")[0]) for r in tame[1:] if r.split(",")[0] != ""]
rc, out, err = run(decl, QS[1], {})
got = [int(x) for x in list(csv.reader(io.StringIO(out.decode())))[1]] if rc == 0 else None
check(got == [N, sum(iv), min(iv), max(iv)], "oracle: count, sum, min, max of i", f"got={got}")
rc, out, err = run(decl, QS[0], {})
check(rc == 0 and out.decode().split("\n")[1] == str(N), "oracle: count equals the row count")
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
