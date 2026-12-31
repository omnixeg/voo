import os, shutil, subprocess, sys, tempfile, time
import numpy as np, pandas as pd
NAT, WASM = sys.argv[1], sys.argv[2]
rng = np.random.default_rng(13)
def mk(n):
    return pd.DataFrame({"a": rng.integers(0, 2**53, n, dtype=np.int64).astype(np.uint64), "g": rng.integers(0, 1000, n).astype(np.uint32),
                         "v": rng.random(n), "w": rng.integers(-1000, 1000, n), "region": rng.choice(["EU", "US", "APAC", "LATAM"], n)})
d = tempfile.mkdtemp(prefix="voo-wp-", dir=os.path.expanduser("~/.cache"))
mk(200_000).to_csv(f"{d}/t.csv", index=False)
H = 'table t(a: u64, g: u32, v: f64, w: i64, region: str) from "t.csv";\n'
qs = ["t |> sort(a) |> select(a);", "t |> sort(w, desc: true) |> select(w);", "t |> sort(v) |> select(v);",
      "t |> group(g) |> agg(s: sum(v), n: count(), m: mean(v), lo: min(w), hi: max(w));",
      "t |> group(region) |> agg(r: corr(v, w), sw: sum(w));", "t |> group(region, g) |> agg(n: count());",
      "t |> filter(v > 0.5 and g < 100) |> agg(n: count(), s: sum(v), r: corr(v, w));",
      "t |> filter(g < 5 and w >= 0) |> sort(w, a) |> limit(50) |> select(w, a);",
      "t |> sort(region, v, desc: true) |> limit(100) |> select(region, v);"]
bad = 0
for q in qs:
    open(f"{d}/q.voo", "w").write(H + q + "\n")
    a = subprocess.run([NAT, "run", f"{d}/q.voo"], capture_output=True)
    b = subprocess.run(["wasmtime", "run", f"--dir={d}", WASM, "run", f"{d}/q.voo"], capture_output=True)
    same = a.returncode == 0 == b.returncode and a.stdout == b.stdout and len(a.stdout) > 0
    bad += not same
    print("PASS" if same else "FAIL", q[:60], len(a.stdout), "bytes", "" if same else (a.returncode, b.returncode, b.stderr[:120]))
# error path parity
open(f"{d}/q.voo", "w").write('table m(a: i64) from "missing.csv";\nm |> limit(1);\n')
a = subprocess.run([NAT, "run", f"{d}/q.voo"], capture_output=True, text=True)
b = subprocess.run(["wasmtime", "run", f"--dir={d}", WASM, "run", f"{d}/q.voo"], capture_output=True, text=True)
ok = a.returncode == 1 == b.returncode and "cannot read" in b.stderr
bad += not ok; print("PASS" if ok else "FAIL", "runtime error exit code and message", a.returncode, b.returncode, b.stderr[:100].strip())
# timing, 1e6 rows
mk(1_000_000).to_csv(f"{d}/t.csv", index=False)
def best(cmd, k=3):
    r = 1e18
    for _ in range(k):
        t = time.perf_counter()
        with open(f"{d}/o.csv", "w") as o: subprocess.run(cmd, stdout=o, stderr=subprocess.PIPE, check=True)
        r = min(r, time.perf_counter() - t)
    return r * 1e3
print("case,native_ms,wasm_ms,wasm/native")
for name, q in [("sort u64", "t |> sort(a) |> select(a);"), ("group 1000 keys", "t |> group(g) |> agg(s: sum(v), n: count(), m: mean(v));"), ("global corr", "t |> agg(r: corr(v, w));")]:
    open(f"{d}/q.voo", "w").write(H + q + "\n")
    n = best(["taskset", "-c", "4", NAT, "run", f"{d}/q.voo"])
    w = best(["taskset", "-c", "4", "wasmtime", "run", f"--dir={d}", WASM, "run", f"{d}/q.voo"])
    print(f"{name},{n:.0f},{w:.0f},{w/n:.2f}x", flush=True)
shutil.rmtree(d)
sys.exit(1 if bad else 0)
