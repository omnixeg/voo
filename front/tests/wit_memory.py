import os, re, shutil, subprocess, sys, tempfile
W, NATIVE = sys.argv[1], sys.argv[2]
d = tempfile.mkdtemp(prefix="voo-witm-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
def wstr(s):
    o = ['"']
    for ch in s:
        if ch == "\\": o.append("\\\\")
        elif ch == '"': o.append('\\"')
        elif ch == "\n": o.append("\\n")
        elif ch == "\r": o.append("\\r")
        elif ch == "\t": o.append("\\t")
        elif ord(ch) < 32: o.append("\\u{%x}" % ord(ch))
        else: o.append(ch)
    o.append('"')
    return "".join(o)
def unwave(lit):
    s, i, out = lit[1:-1], 0, []
    while i < len(s):
        c = s[i]
        if c != "\\": out.append(c); i += 1; continue
        e = s[i + 1]
        if e == "u":
            j = s.index("}", i); out.append(chr(int(s[i + 3:j], 16))); i = j + 1; continue
        out.append({"n": "\n", "r": "\r", "t": "\t", "0": "\0", "\\": "\\", '"': '"', "'": "'"}[e]); i += 2
    return "".join(out)
def run_files(src, files):
    lst = "[" + ", ".join("{path: %s, text: %s}" % (wstr(p), wstr(t)) for p, t in files.items()) + "]"
    r = subprocess.run(["wasmtime", "run", "--dir", d, "--invoke", f"run-files({wstr(src)}, {lst})", W], capture_output=True, text=True, timeout=120)
    m = re.match(r'^(ok|err)\((".*")\)\s*$', r.stdout, re.S)
    if r.returncode != 0 or not m: return None, f"rc={r.returncode} out={r.stdout[:80]!r} err={r.stderr[:160]!r}"
    return (m.group(1), unwave(m.group(2))), None
def native(src):
    with open(f"{d}/q.voo", "w") as f: f.write(src)
    r = subprocess.run([NATIVE, "run", f"{d}/q.voo"], capture_output=True, cwd=d, timeout=60)
    return r.returncode, r.stdout.decode()
A = "id,s,n\n1,a,5\n2,b,\n3,\"x,y\",7\n4,\"two\nlines\",-2\n5,é日,9\n"
B = "k,v\n1,0.5\n2,\n1,2.25\n"
open(f"{d}/a.csv", "w", encoding="utf-8", newline="").write(A)
open(f"{d}/b.csv", "w", encoding="utf-8", newline="").write(B)
DECL = 'table a(id: u64, s: str, n: i64) from "a.csv";\ntable b(k: u32, v: f64) from "b.csv";\n'
QS = ["a |> select(id, s, n);", "a |> filter(n > 0) |> select(id, n);", "a |> sort(s, desc: true) |> select(s, id);",
      "a |> group(s) |> agg(c: count(), sn: sum(n)) |> sort(s);", "b |> group(k) |> agg(c: count(), sv: sum(v)) |> sort(k);", "a |> select(id); b |> select(k, v);"]
for q in QS:
    src = DECL + q + "\n"
    rc, want = native(src)
    got, err = run_files(src, {"a.csv": A, "b.csv": B})
    check(rc == 0 and got == ("ok", want), f"component run-files equals the native disk run: {q}", err or "")
got, err = run_files(DECL + "a |> select(id);\n", {"b.csv": B})
check(got is not None and got[0] == "err" and "not among the provided files" in got[1], "a file mounted in the sandbox but not provided is an error", err or str(got)[:100])
got, err = run_files(DECL + 'a |> select(id) |> write("out.csv");\n', {"a.csv": A, "b.csv": B})
check(got is not None and got[0] == "err" and not os.path.exists(f"{d}/out.csv"), "write is refused and creates nothing", err or str(got)[:100])
got, err = run_files(DECL + "a |> select(nope);\n", {"a.csv": A, "b.csv": B})
check(got is not None and got[0] == "err" and "nope" in got[1], "diagnostics come back as an error string", err or "")
got, err = run_files(DECL + "a |> select(id);\n", {})
check(got is not None and got[0] == "err", "empty file list: error, no crash", err or "")
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
