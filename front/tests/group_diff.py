import collections, csv, io, os, random, shutil, subprocess, sys, tempfile
BIN = sys.argv[1]
rnd = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
d = tempfile.mkdtemp(prefix="voo-gd-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
N = 30_000
I64 = ["0", "1", "-1", "7", "-7", "9223372036854775807", "-9223372036854775808", "4611686018427387904", "-4611686018427387905"]
U64 = ["0", "1", "255", "65536", "9223372036854775808", "18446744073709551615", "4294967296"]
FL = ["0", "-0", "1.5", "-1.5", "NaN", "inf", "-inf", "3.25", "1e308", "-1e-300", "0.1"]
S = ["a", "b", "", "é", "日本", "zz"]
rows = ["i,u,w,f,b,s,ni,hi,v"]
for k in range(N):
    hi = str(rnd.randint(-10**12, 10**12)) if k % 3 else str(k)
    rows.append(",".join([rnd.choice(I64), str(rnd.randint(0, 4_294_967_295)) if rnd.random() < .3 else str(rnd.randint(0, 5)), rnd.choice(U64), rnd.choice(FL),
        rnd.choice(["true", "false"]), rnd.choice(S), "" if rnd.random() < .1 else str(rnd.randint(-3, 3)), hi, f"{rnd.random()*100:.3f}"]))
open(f"{d}/t.csv", "w", encoding="utf-8").write("\n".join(rows) + "\n")
H = 'table t(i: i64, u: u32, w: u64, f: f64, b: bool, s: str, ni: i64, hi: i64, v: f64) from "t.csv";\n'
def run(q, extra):
    with open(f"{d}/q.voo", "w") as fh: fh.write(H + q + "\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env.update(extra)
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout, r.stderr.replace(d.encode(), b"D")
QS = [f"t |> group({k}) |> agg(n: count(), sm: sum(v), m: max(v));" for k in ("i", "u", "w", "f", "b", "s", "ni", "hi")]
QS += ["t |> group(i, b) |> agg(n: count());", "t |> group(s, u) |> agg(n: count(), sm: sum(v));", "t |> filter(v > 50.0) |> group(hi) |> agg(n: count());"]
for q in QS:
    ref = run(q, {"VOO_NO_RADIX_GROUPS": "1", "VOO_THREADS": "1"})
    for extra in ({"VOO_THREADS": "1"}, {"VOO_THREADS": "16"}):
        got = run(q, extra)
        check(got == ref and ref[0] == 0, f"radix vs comparison order: {q[:50]} {extra['VOO_THREADS']}t", (got[2] or b"")[:60].decode(errors="replace"))
# independent oracle: plain Python, no shared code with the engine's key encoding
cols = list(csv.DictReader(io.StringIO("\n".join(rows) + "\n")))
for col in ("i", "u", "w", "hi"):
    rc, out, err = run(f"t |> group({col}) |> agg(n: count());", {})
    try:
        got = [(int(r[0]), int(r[1])) for r in list(csv.reader(io.StringIO(out.decode())))[1:]]
    except Exception as e:
        got = None
    want = sorted(collections.Counter(int(r[col]) for r in cols).items())
    check(rc == 0 and got == want, f"oracle: group({col}) ascending keys and counts", f"{len(want)} groups")
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
