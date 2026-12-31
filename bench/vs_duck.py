import hashlib, os, shutil, statistics, subprocess, sys, tempfile, time
import duckdb, numpy as np, pandas as pd
VOO = sys.argv[1]
rng = np.random.default_rng(9)
N = 1_000_000
d = tempfile.mkdtemp(prefix="voo-vd-", dir=os.path.expanduser("~/.cache"))
keys = np.array([f"key{i:05d}" for i in range(1000)] + [f"longer-key-with-more-text-{i:07d}" for i in range(100_000)])
pd.DataFrame({"s": keys[rng.integers(0, len(keys), N)], "g": rng.integers(0, 1000, N), "k": rng.integers(0, 1_000_000, N)}).to_csv(f"{d}/t.csv", index=False)
H = 'table t(s: str, g: i64, k: i64) from "t.csv";\n'
COLS = "{'s':'VARCHAR','g':'BIGINT','k':'BIGINT'}"
SRC = f"read_csv('{d}/t.csv', header=true, columns={COLS})"
CASES = [
 ("string group-by (101k groups)", "t |> group(s) |> agg(c: count(), sk: sum(k));", f"SELECT s, count(*) AS c, sum(k) AS sk FROM {SRC} GROUP BY s", True),
 ("string sort", "t |> sort(s) |> select(s);", f"SELECT s FROM {SRC} ORDER BY s", False),
 ("string contains filter", 't |> filter(contains(s, "key0")) |> select(s, k);', f"SELECT s, k FROM {SRC} WHERE contains(s, 'key0')", False),
 ("int group-by (1000 groups)", "t |> group(g) |> agg(c: count(), sk: sum(k));", f"SELECT g, count(*) AS c, sum(k) AS sk FROM {SRC} GROUP BY g", True),
 ("int sort", "t |> sort(k) |> select(k);", f"SELECT k FROM {SRC} ORDER BY k", False),
]
TH = os.environ.get("BENCH_T", "1"); con = duckdb.connect(); con.execute(f"SET threads={TH}")
def voo(q):
    with open(f"{d}/q.voo", "w") as f: f.write(H + q + "\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env["VOO_THREADS"] = TH
    t0 = time.perf_counter()
    with open(f"{d}/v.csv", "wb") as out: r = subprocess.run([VOO, "run", f"{d}/q.voo"], stdout=out, stderr=subprocess.PIPE, env=env, cwd=d)
    return (time.perf_counter() - t0) * 1000, r.returncode
def duck(sql):
    t0 = time.perf_counter()
    con.execute(f"COPY ({sql}) TO '{d}/d.csv' (HEADER, DELIMITER ',')")
    return (time.perf_counter() - t0) * 1000
def lines(p, srt):
    L = open(p, newline="").read().split("\n")
    return sorted(L) if srt else L
print("duckdb", duckdb.__version__, f"| {TH} thread(s) each, 1M rows, median of 7 interleaved", flush=True)
for name, vq, dq, srt in CASES:
    voo(vq); duck(dq)
    tv, td = [], []
    for i in range(7):
        for w in (("v", "d") if i % 2 == 0 else ("d", "v")):
            if w == "v":
                ms, rc = voo(vq); tv.append(ms)
                if rc: print("voo failed rc", rc)
            else: td.append(duck(dq))
    same = lines(f"{d}/v.csv", srt) == lines(f"{d}/d.csv", srt)
    mv, md = statistics.median(tv), statistics.median(td)
    print(f"{name:32} voo {mv:7.1f} ms  duckdb {md:7.1f} ms  voo/duckdb {mv/md:5.2f}x  outputs identical: {same}", flush=True)
shutil.rmtree(d)
