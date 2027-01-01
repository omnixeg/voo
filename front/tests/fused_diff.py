import os, subprocess, sys, tempfile, random
B = sys.argv[1]
d = tempfile.mkdtemp(prefix="voo-fz-", dir=os.path.expanduser("~/.cache"))
rnd = random.Random(3)
def rows(n, keys=50, lo=0, hi=1000, sep="\n"):
    return "".join(f"{rnd.randint(0, keys)},{rnd.randint(lo, hi)},{rnd.randint(lo, hi)}{sep}" for _ in range(n))
BIG = 20000
CASES = {
 "plain": "g,k,h\n" + rows(BIG),
 "negative values": "g,k,h\n" + rows(BIG, lo=-500, hi=500),
 "negative keys": "g,k,h\n" + "".join(f"{rnd.randint(-20, 20)},{rnd.randint(1,9)},{rnd.randint(1,9)}\n" for _ in range(BIG)),
 "plus and spaces": "g,k,h\n" + rows(BIG) + "+5, 7 ,8\n 3,+4,  9\n",
 "leading zeros": "g,k,h\n" + rows(BIG) + "007,0008,09\n",
 "empty field (null)": "g,k,h\n" + rows(BIG) + "5,,7\n",
 "empty key": "g,k,h\n" + rows(BIG) + ",3,4\n",
 "not a number": "g,k,h\n" + rows(BIG) + "5,abc,7\n",
 "float in int column": "g,k,h\n" + rows(BIG) + "5,1.5,7\n",
 "too few fields": "g,k,h\n" + rows(BIG) + "5,6\n",
 "too many fields": "g,k,h\n" + rows(BIG) + "5,6,7,8\n",
 "quoted field": "g,k,h\n" + rows(BIG) + '5,"6",7\n',
 "CRLF": "g,k,h\r\n" + rows(BIG, sep="\r\n"),
 "header only": "g,k,h\n",
 "no trailing newline": "g,k,h\n" + rows(BIG).rstrip("\n"),
 "blank lines": "g,k,h\n" + rows(BIG // 2) + "\n\n" + rows(BIG // 2),
 "near i64 max sum": "g,k,h\n" + "1,4611686018427387904,1\n" * 3 + rows(BIG),
 "i64 min values": "g,k,h\n" + "1,-9223372036854775808,1\n1,-1,1\n" + rows(BIG),
 "u64 max": "g,k,h\n" + "1,18446744073709551615,1\n" + rows(BIG),
 "many distinct keys": "g,k,h\n" + "".join(f"{i},{i % 7},{i % 5}\n" for i in range(BIG)),
 "one key": "g,k,h\n" + "".join(f"1,{rnd.randint(1,99)},2\n" for _ in range(BIG)),
 "key u32 overflow": "g,k,h\n" + rows(BIG) + "4294967296,1,1\n",
}
QUERIES = {
 "i64 count+sum": 'table t(g: i64, k: i64, h: i64) from "t.csv";\nt |> group(g) |> agg(c: count(), s: sum(k));\n',
 "i64 four aggs": 'table t(g: i64, k: i64, h: i64) from "t.csv";\nt |> group(g) |> agg(c: count(), s: sum(k), lo: min(h), hi: max(h));\n',
 "u32 key, u64 value": 'table t(g: u32, k: u64, h: i64) from "t.csv";\nt |> group(g) |> agg(c: count(), s: sum(k));\n',
 "u64 key": 'table t(g: u64, k: i64, h: i64) from "t.csv";\nt |> group(g) |> agg(s: sum(h), m: max(k));\n',
}
def run(q, data, nofuse, threads):
    open(f"{d}/t.csv", "w", newline="").write(data)
    open(f"{d}/q.voo", "w").write(q)
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}
    env["VOO_THREADS"] = str(threads)
    if nofuse:
        env["VOO_NO_FUSE"] = "1"
    r = subprocess.run([B, "run", f"{d}/q.voo"], capture_output=True, cwd=d, env=env)
    return r.returncode, r.stdout, r.stderr.replace(d.encode(), b"<D>")
bad = n = 0
for qn, q in QUERIES.items():
    for cn, data in CASES.items():
        for th in (1, 2, 3, 8, 16):
            a = run(q, data, True, th)
            b = run(q, data, False, th)
            n += 1
            if a != b:
                bad += 1
                print("DIFF", qn, "|", cn, "| threads", th, "| rc", a[0], b[0], "|", a[2][:70], "|", b[2][:70], flush=True)
print(f"compared {n} runs (query x input x threads), differences: {bad}")
import shutil
shutil.rmtree(d, ignore_errors=True)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
