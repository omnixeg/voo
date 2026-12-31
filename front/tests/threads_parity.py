import os, shutil, subprocess, sys, tempfile
import numpy as np, pandas as pd
BIN = sys.argv[1]
rng = np.random.default_rng(17)
N = 300_000
df = pd.DataFrame({"a": rng.integers(0, 2**53, N, dtype=np.int64).astype(np.uint64), "g": rng.integers(0, 1000, N).astype(np.uint32),
                   "v": rng.random(N), "w": rng.integers(-1000, 1000, N), "region": rng.choice(["EU", "US", "APAC", "LATAM"], N)})
d = tempfile.mkdtemp(prefix="voo-thr-", dir=os.path.expanduser("~/.cache"))
H = 'table t(a: u64, g: u32, v: f64, w: i64, region: str) from "t.csv";\n'
def write(lines): open(f"{d}/t.csv", "w").write("\n".join(lines) + "\n")
base = df.to_csv(index=False).splitlines()
good = base[:1000] + [""] + base[1000:150000] + ["", ""] + base[150000:]
bad_float = list(good); bad_float[200_123] = bad_float[200_123].replace(",", ",x", 1) if False else "1,2,notafloat,4,EU"
ragged = list(good); ragged[250_000] = "1,2,3"
bad_first = list(good); bad_first[5] = "1,2,3"; bad_first[290_000] = "9,9,9"
sets = {"good": good, "bad_float_deep": bad_float, "ragged": ragged, "two_errors_first_wins": bad_first}
qs = ["t |> group(g) |> agg(s: sum(v), m: mean(v), r: corr(v, w), lo: min(w), hi: max(a), n: count());", "t |> agg(n: count(), s: sum(v), r: corr(v, w), lo: min(w));", "t |> agg(s: sum(a));", "t |> group(region) |> agg(s: sum(a));",
      "t |> filter(w / (g - 500) > 1) |> agg(n: count());", 't |> filter(region == "EU" and v > 0.5) |> sort(a) |> limit(5);', "t |> filter(v > 0.5) |> agg(n: count(), s: sum(w));", "t |> sort(a) |> select(a);", "t |> group(region) |> agg(n: count(), s: sum(v), r: corr(v, w));", "t |> filter(g < 3) |> sort(w, a) |> limit(20);"]
bad = 0
for sname, lines in sets.items():
    write(lines)
    for q in qs:
        open(f"{d}/q.voo", "w").write(H + q + "\n")
        runs = {}
        for th in ("1", "2", "4", "7", "16", "64"):
            r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, env={**os.environ, "VOO_THREADS": th})
            runs[th] = (r.returncode, r.stdout, r.stderr.replace(d.encode(), b"D"))
        same = all(v == runs["1"] for v in runs.values())
        bad += not same
        msg = runs["1"][2][:90].decode() if runs["1"][0] else f"{len(runs['1'][1])} bytes"
        print("PASS" if same else "FAIL", sname, q[:34], "rc", runs["1"][0], msg)
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
