import csv, io, os, random, shutil, subprocess, sys, tempfile
BIN, OLD = sys.argv[1], sys.argv[2]
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
d = tempfile.mkdtemp(prefix="voo-rd-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
N = 60000
POOL = ["plain", "é日本語", "🙂🙂🙂", "x" * 30, "", "ü" * 7, "k%d"]
def s():
    w = rnd.choice(POOL)
    return (w % rnd.randint(0, 999) if "%d" in w else w) + rnd.choice(["", "é", "日", "z" * rnd.randint(0, 20)])
rows = [(i, s(), rnd.randint(-99, 99)) for i in range(N)]
body = "".join(f"{i},{x},{n}\n" for i, x, n in rows).encode("utf-8")
hdr = b"id,s,n\n"
good = hdr + body
print("INFO file size bytes:", len(good))
def corrupt(frac, b=good):
    p = hdr.__len__() + int((len(b) - len(hdr)) * frac)
    out = bytearray(b); out[p] = 0xFF
    return bytes(out)
FILES = {"valid": good, "no_trailing_newline": good[:-1], "crlf": good.replace(b"\n", b"\r\n"),
         "truncated_multibyte_at_eof": good + "é".encode()[:1], "header_only": hdr, "empty": b""}
for fr in (0.0, 0.001, 0.124, 0.125, 0.126, 0.25, 0.5, 0.874, 0.999):
    FILES[f"invalid_byte_at_{fr}"] = corrupt(fr)
for name, b in FILES.items():
    with open(f"{d}/{name}.csv", "wb") as f: f.write(b)
def run(binp, name, q, th):
    with open(f"{d}/q.voo", "w") as fh: fh.write(f'table t(id: u64, s: str, n: i64) from "{name}.csv";\n{q}\n')
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}; env["VOO_THREADS"] = th
    r = subprocess.run([binp, "run", f"{d}/q.voo"], capture_output=True, env=env, cwd=d)
    return r.returncode, r.stdout, r.stderr.decode().replace(d, "D")
Q = "t |> group(s) |> agg(c: count(), sn: sum(n)) |> sort(s);"
for name in list(FILES) + ["missing"]:
    for th in ("1", "2", "3", "8", "16"):
        a = run(BIN, name, Q, th); b = run(OLD, name, Q, th)
        check(a == b, f"{name}: equals the old binary (stdout, stderr, rc), {th} threads", a[2][:60].strip())
oks = {name: run(OLD, name, Q, "8")[0] for name in FILES}
print("INFO old binary rc per file:", {k: v for k, v in oks.items()})
def parse(out): return list(csv.reader(io.StringIO(out.decode(), newline="")))[1:]
for th in ("1", "2", "8", "16"):
    rc, out, err = run(BIN, "valid", "t |> select(id, s, n);", th)
    check(rc == 0 and parse(out) == [[str(i), x, str(n)] for i, x, n in rows], f"oracle: all rows and strings round-trip, {th} threads", err[:60])
rc, out, err = run(BIN, "invalid_byte_at_0.5", Q, "8")
check(rc != 0 and b"" == out, "oracle: a file with an invalid byte is rejected, not read", err[:80].strip())
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
