import csv, io, os, random, shutil, subprocess, sys, tempfile
BIN = sys.argv[1]
rnd = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
d = tempfile.mkdtemp(prefix="voo-lz-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
def decl(fn): return f'table t(id: u64, a: i64, b: f64, c: str, e: i64) from "{fn}";\n'
def run(fn, q, lazy, th="1"):
    with open(f"{d}/q.voo", "w") as fh: fh.write(decl(fn) + q + "\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}
    env["VOO_THREADS"] = th
    if lazy: env["VOO_LAZY_VALIDATE"] = "1"
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout, r.stderr.replace(d.encode(), b"D")
N = 3000
STR = ["plain", "a,b", 'say "hi"', "two\nlines", "", "x", "é"]
rows = []
for i in range(N):
    rows.append([i, None if rnd.random() < .08 else rnd.randint(0, 10), None if rnd.random() < .08 else round(rnd.uniform(-5, 5), 3),
                 rnd.choice(STR), None if rnd.random() < .08 else rnd.randint(-50, 50)])
def fmt(v): return "" if v is None else str(v)
def write(name, rs, nl="\n", blanks=False, edits=None):
    out = io.StringIO(newline="")
    w = csv.writer(out, lineterminator=nl)
    w.writerow(["id", "a", "b", "c", "e"])
    for i, r in enumerate(rs):
        rr = [fmt(x) for x in r]
        if edits and i in edits: rr = edits[i](rr)
        w.writerow(rr)
        if blanks and i % 7 == 0: out.write(nl)
    with open(f"{d}/{name}", "w", newline="") as f: f.write(out.getvalue())
write("t_lf.csv", rows)
write("t_crlf.csv", rows, nl="\r\n", blanks=True)
QS = [
    "t |> filter(a > 3) |> agg(n: count(), sb: sum(b), se: sum(e));",
    "t |> filter(a > 3 and e < 0) |> select(id, c);",
    'filter_c',
    "t |> filter(is_null(b)) |> select(id, a, c);",
    "t |> filter(a > 100000) |> select(id, e);",
    "t |> filter(a > 3) |> sort(e, id) |> limit(5);",
    "t |> filter(a > -1000) |> select(id, a, b, c, e);",
    "t |> filter(a > 3 and b > -9.0 and e > -99 and id >= 0 and contains(c, \"\")) |> select(id);",
]
QS[2] = 't |> filter(contains(c, "x")) |> agg(n: count(), s: sum(a));'
for fn in ("t_lf.csv", "t_crlf.csv"):
    for k, q in enumerate(QS):
        for th in ("1", "16"):
            ref = run(fn, q, False, th); got = run(fn, q, True, th)
            check(got == ref, f"lazy equals strict: {fn} q{k}, {th} threads", got[2][:60].decode(errors="replace"))
def expect(rs):
    kept = [r for r in rs if r[1] is not None and r[1] > 3]
    es = [r[4] for r in kept if r[4] is not None]
    return f"n,se\n{len(kept)},{sum(es)}\n".encode(), f"n,si\n{len(kept)},{sum(r[0] for r in kept)}\n".encode()
Q_E = "t |> filter(a > 3) |> agg(n: count(), se: sum(e));"
Q_I = "t |> filter(a > 3) |> agg(n: count(), si: sum(id));"
rc, out, err = run("t_lf.csv", Q_E, True)
check(rc == 0 and out == expect(rows)[0], "oracle: count and sum(e) of the kept rows", f"{out!r}")
rows2 = [list(r) for r in rows]
rows2[100][1] = 0
write("bad_rej_e.csv", rows2, edits={100: lambda rr: rr[:4] + ["oops"]})
s = run("bad_rej_e.csv", Q_E, False); l = run("bad_rej_e.csv", Q_E, True)
check(s[0] == 1 and l[0] == 0 and l[1] == expect(rows2)[0], "bad e in a rejected row: strict fails, lazy loads and matches the oracle", f"strict_rc={s[0]} lazy_rc={l[0]}")
write("bad_rej_id.csv", rows2, edits={100: lambda rr: ["-1"] + rr[1:]})
s = run("bad_rej_id.csv", Q_I, False); l = run("bad_rej_id.csv", Q_I, True)
exp_i = expect(rows2)[1]
check(s[0] == 1 and l[0] == 0 and l[1] == exp_i, "bad id (u64) in a rejected row: strict fails, lazy loads and matches the oracle", f"strict_rc={s[0]} lazy_rc={l[0]}")
rows3 = [list(r) for r in rows]; rows3[100][1] = 9
write("bad_kept_e.csv", rows3, edits={100: lambda rr: rr[:4] + ["oops"]})
s = run("bad_kept_e.csv", Q_E, False); l = run("bad_kept_e.csv", Q_E, True)
check(s[0] == 1 and l == s, "bad e in a kept row: lazy gives the strict error", s[2][:70].decode(errors="replace"))
write("bad_filter_col.csv", rows2, edits={100: lambda rr: [rr[0], "zzz"] + rr[2:]})
s = run("bad_filter_col.csv", Q_E, False); l = run("bad_filter_col.csv", Q_E, True)
check(s[0] == 1 and l == s, "bad value in the filter column: same error", s[2][:70].decode(errors="replace"))
write("ragged_rej.csv", rows2, edits={100: lambda rr: rr[:-1]})
s = run("ragged_rej.csv", Q_E, False); l = run("ragged_rej.csv", Q_E, True)
check(s[0] == 1 and l == s, "wrong field count in a rejected row is still an error", s[2][:70].decode(errors="replace"))
write("bad_all_rej.csv", rows, edits={5: lambda rr: rr[:4] + ["oops"]})
Q_N = "t |> filter(a > 1000) |> select(id, e);"
s = run("bad_all_rej.csv", Q_N, False); l = run("bad_all_rej.csv", Q_N, True)
check(s[0] == 1 and l[0] == 0 and l[1] == b"id,e\n", "all rows rejected, bad value in one: strict fails, lazy gives the header only", f"strict_rc={s[0]} lazy_rc={l[0]} out={l[1]!r}")
write("blank_bad.csv", rows2, nl="\n", blanks=True, edits={100: lambda rr: rr[:4] + ["oops"]})
s = run("blank_bad.csv", Q_E, False); l = run("blank_bad.csv", Q_E, True)
check(s[0] == 1 and l[0] == 0 and l[1] == expect(rows2)[0], "blank lines plus a bad value in a rejected row: strict fails, lazy loads and matches the oracle", f"strict_rc={s[0]} lazy_rc={l[0]}")
for th in ("1", "3", "16"):
    l = run("bad_rej_e.csv", Q_E, True, th)
    check(l[0] == 0 and l[1] == expect(rows2)[0], f"bad e in a rejected row, lazy, {th} threads")
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
