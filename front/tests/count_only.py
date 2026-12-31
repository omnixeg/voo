import os, shutil, subprocess, sys, tempfile
BIN = sys.argv[1]
d = tempfile.mkdtemp(prefix="voo-co-", dir=os.path.expanduser("~/.cache"))
open(f"{d}/t.csv", "w").write("a,b,c\n1,2,x\n3,,y\n5,6,z\n7,8,w\n")
H = 'table t(a: i64, b: i64, c: str) from "t.csv";\n'
CASES = [
    ("bare count", "t |> agg(n: count());", "n\n4"),
    ("count after limit", "t |> limit(2) |> agg(n: count());", "n\n2"),
    ("count after filter", "t |> filter(a > 2) |> agg(n: count());", "n\n3"),
    ("count and sum", "t |> agg(n: count(), s: sum(a));", "n,s\n4,16"),
    ("group count", "t |> group(c) |> agg(n: count());", None),
]
bad = 0
for name, q, want in CASES:
    open(f"{d}/q.voo", "w").write(H + q + "\n")
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, cwd=d)
    out = r.stdout.decode().strip()
    ok = r.returncode == 0 and (want is None or out == want)
    bad += not ok
    print("PASS" if ok else "FAIL", name, "" if ok else f"rc={r.returncode} out={out!r} err={r.stderr.decode().strip()[:80]!r}")
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
