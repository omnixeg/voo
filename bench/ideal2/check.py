import subprocess, time, statistics, duckdb
import os
HERE = os.path.dirname(os.path.abspath(__file__))
B = os.path.join(HERE, "target", "release", "ideal2")
F = os.path.join(HERE, "t.csv")
COLS = "{'s':'VARCHAR','g':'BIGINT','k':'BIGINT'}"
def duck_rows(col):
    con = duckdb.connect()
    r = con.execute(f"SELECT {col}, count(*) c, sum(k) sk FROM read_csv('{F}', header=true, columns={COLS}) GROUP BY {col}").fetchall()
    return sorted((str(a), int(b), int(c)) for a, b, c in r)
def mine(mode, T, out):
    r = subprocess.run([B, F, mode, str(T), out], capture_output=True, text=True)
    ms = float(r.stderr.split("total")[1].split("ms")[0])
    stages = r.stderr.strip()
    return ms, stages
for mode, col in (("int", "g"), ("str", "s")):
    ms, _ = mine(mode, 8, os.path.join(HERE, "o.csv"))
    lines = open(os.path.join(HERE, "o.csv")).read().strip().split("\n")[1:]
    got = sorted((a, int(b), int(c)) for a, b, c in (l.split(",") for l in lines))
    want = duck_rows(col)
    print(f"correctness {mode}: {len(got)} groups, identical to DuckDB: {got == want}")
for mode, name in (("int", "int group-by (1000 groups)"), ("str", "string group-by (101k groups)")):
    for T in (1, 8):
        mine(mode, T, os.path.join(HERE, "o.csv"))
        runs = [mine(mode, T, os.path.join(HERE, "o.csv")) for _ in range(7)]
        tot = sorted(r[0] for r in runs)
        print(f"ideal {name} threads={T}: median {tot[3]:.1f} ms (min {tot[0]:.1f}) | last stages: {runs[-1][1].split('|',1)[1].strip()}")
