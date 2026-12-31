import collections, os, random, shutil, subprocess, sys, tempfile
BIN = sys.argv[1]
PER = int(sys.argv[2]) if len(sys.argv) > 2 else 60
SEED = int(sys.argv[3]) if len(sys.argv) > 3 else 1
N = 600
rnd = random.Random(SEED)
d = tempfile.mkdtemp(prefix="voo-vd-", dir=os.path.expanduser("~/.cache"))
H = 'table t(a: i64, b: u32, c: f64, d: bool, e: i64) from "t.csv";\n'

def make(wild):
    rows = ["a,b,c,d,e"]
    for _ in range(N):
        def nul(v, p=0.12): return "" if rnd.random() < p else v
        a = rnd.choice(["0", "1", "-1", "2", "3", "7", "-5", "100", "12", "-40"])
        if wild and rnd.random() < 0.08: a = rnd.choice(["9223372036854775807", "-9223372036854775808", "4611686018427387904"])
        c = rnd.choice(["0.5", "-1.25", "2", "0", "3.75", "100.5", "-0.5"])
        if wild and rnd.random() < 0.15: c = rnd.choice(["NaN", "inf", "-inf", "1e308", "-0"])
        b = rnd.choice(["0", "1", "2", "5", "17"])
        if wild and rnd.random() < 0.08: b = "4294967295"
        e = rnd.choice(["1", "-1", "3", "5", "2", "1", "3", "0"])
        if wild and rnd.random() < 0.05: e = rnd.choice(["9223372036854775807", "-9223372036854775808"])
        rows.append(",".join([nul(a), b, nul(c), nul(rnd.choice(["true", "false"]), 0.10), e]))
    return "\n".join(rows) + "\n"

LEAVES = ["a", "b", "c", "e", "1", "0", "-3", "2", "0.5", "1.5", "100"]
SAFE = ["2", "3", "-7", "0.5", "4", "1.5"]
def num(dep):
    if dep <= 0 or rnd.random() < 0.3: return rnd.choice(LEAVES)
    k = rnd.random()
    if k < 0.55:
        op = rnd.choice(["+", "-", "*", "/"])
        rhs = rnd.choice(SAFE) if op == "/" and rnd.random() < 0.7 else num(dep - 1)
        return f"({num(dep - 1)} {op} {rhs})"
    if k < 0.67: return f"(-{num(dep - 1)})"
    return f"coalesce({num(dep - 1)}, {num(dep - 1)})"
def boolx(dep):
    if dep <= 0 or rnd.random() < 0.2: return rnd.choice(["d", "true", "false", f"is_null({rnd.choice(LEAVES[:4])})"])
    k = rnd.random()
    if k < 0.4: return f"({num(dep - 1)} {rnd.choice(['<', '<=', '>', '>=', '==', '!='])} {num(dep - 1)})"
    if k < 0.65: return f"({boolx(dep - 1)} {rnd.choice(['and', 'or'])} {boolx(dep - 1)})"
    if k < 0.75: return f"(not {boolx(dep - 1)})"
    if k < 0.85: return f"is_null({num(dep - 1)})"
    return f"coalesce({boolx(dep - 1)}, {boolx(dep - 1)})"

CATS = {
    "filter+count": lambda: f"t |> filter({boolx(3)}) |> agg(n: count());",
    "filter rows": lambda: f"t |> filter({boolx(2)}) |> select(a, c);",
    "mutate num": lambda: f"t |> mutate(m: {num(3)}) |> select(m);",
    "mutate bool": lambda: f"t |> mutate(m: {boolx(3)}) |> select(m);",
    "sum over expr": lambda: f"t |> agg(s: sum({num(2)}), n: count());",
}
MODES = [{"VOO_NO_VEC": "1"}, {}, {"VOO_THREADS": "7", "VOO_VEC_CHUNK": "97"}]
def run(q, extra):
    open(f"{d}/q.voo", "w").write(H + q + "\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}
    env.update(extra)
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, env=env)
    return (r.returncode, r.stdout, r.stderr.replace(d.encode(), b"D"))

bad = 0
for wild in (False, True):
    open(f"{d}/t.csv", "w").write(make(wild))
    for cat, gen in CATS.items():
        kinds = collections.Counter(); mism = []
        for _ in range(PER):
            q = gen()
            res = [run(q, m) for m in MODES]
            kinds["ok" if res[0][0] == 0 else ("compile" if res[0][2].startswith(b"error[") else "runtime")] += 1
            if not (res[0] == res[1] == res[2]):
                mism.append((q, [(x[0], x[1][:60], x[2][:80]) for x in res]))
        bad += len(mism)
        print("PASS" if not mism else "FAIL", f"{'wild' if wild else 'tame'} {cat}: {PER} queries, ok={kinds['ok']} runtime_err={kinds['runtime']} compile_err={kinds['compile']} mismatches={len(mism)}", flush=True)
        for q, r in mism[:2]: print("   ", q, r)
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
