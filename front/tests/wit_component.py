import os, re, subprocess, sys, tempfile, shutil
W, NATIVE = sys.argv[1], sys.argv[2]
HERE = os.path.dirname(os.path.abspath(__file__))
d = tempfile.mkdtemp(prefix="voo-wit-", dir=os.path.expanduser("~/.cache"))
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
    assert lit[0] == '"' and lit[-1] == '"', lit[:40]
    s, i, out = lit[1:-1], 0, []
    while i < len(s):
        c = s[i]
        if c != "\\": out.append(c); i += 1; continue
        e = s[i + 1]
        if e == "u":
            j = s.index("}", i); out.append(chr(int(s[i + 3:j], 16))); i = j + 1; continue
        out.append({"n": "\n", "r": "\r", "t": "\t", "0": "\0", "\\": "\\", '"': '"', "'": "'"}[e]); i += 2
    return "".join(out)
def call(fn, *args):
    r = subprocess.run(["wasmtime", "run", "--dir", d, "--invoke", f"{fn}({', '.join(wstr(a) for a in args)})", W], capture_output=True, text=True, timeout=120)
    return r.returncode, r.stdout, r.stderr
def comp_run(src):
    rc, out, err = call("run", src, d)
    m = re.match(r'^(ok|err)\((".*")\)\s*$', out, re.S)
    if rc != 0 or not m: return None, f"rc={rc} out={out[:80]!r} err={err[:120]!r}"
    return (m.group(1), unwave(m.group(2))), None
def comp_check(src):
    rc, out, err = call("check", src)
    if rc != 0: return None, f"rc={rc} err={err[:120]!r}"
    items = re.findall(r'\{code: "(E\d+)", message: ".*?", start: (\d+), end: (\d+)\}', out, re.S)
    if out.strip() != "[]" and len(items) != out.count("{code:"): return None, f"unparsed: {out[:200]!r}"
    return [(c, int(s), int(e)) for c, s, e in items], None
def native(src):
    with open(f"{d}/q.voo", "w") as f: f.write(src)
    r = subprocess.run([NATIVE, "run", f"{d}/q.voo"], capture_output=True, cwd=d, timeout=60)
    return r.returncode, r.stdout.decode(), r.stderr.decode().replace(d, "D")

# ---- check(): every fixture ----
nv = ni = 0
for sub in ("valid", "invalid"):
    for fn in sorted(os.listdir(f"{HERE}/{sub}")):
        if not fn.endswith(".voo"): continue
        src = open(f"{HERE}/{sub}/{fn}", encoding="utf-8").read()
        got, err = comp_check(src)
        if got is None: check(False, f"check {sub}/{fn}", err); continue
        if sub == "valid":
            nv += 1; check(got == [], f"check valid/{fn}", str(got)[:80])
        else:
            ni += 1
            want = sorted(src.splitlines()[0].split("# expect:")[1].split())
            nbytes = len(src.encode("utf-8"))
            spans_ok = all(0 <= s <= e <= nbytes for _, s, e in got)
            check(sorted(c for c, _, _ in got) == want and spans_ok, f"check invalid/{fn}", f"want={want} got={[c for c,_,_ in got]} spans_ok={spans_ok}")
check(nv >= 20 and ni >= 35, "fixture counts exercised", f"valid={nv} invalid={ni}")

# ---- run(): parity with the native binary ----
with open(f"{d}/t.csv", "w", newline="") as f:
    f.write('id,name,v,flag\n1,alpha,1.5,true\n2,"be,ta",,false\n3,"multi\nline",2.5,\n4,gamma,-1,true\n5,alpha,10,false\n')
H = 'table t(id: u64, name: str, v: f64, flag: bool) from "t.csv";\n'
QS = [
    "t |> agg(n: count(), s: sum(v), m: mean(v));",
    "t |> group(name) |> agg(n: count(), s: sum(v));",
    "t |> filter(v > 0) |> select(id, name);",
    "t |> sort(v, desc: true) |> limit(2);",
    "t |> mutate(l: len(name), u: upper(name)) |> select(id, l, u);",
    "t |> filter(is_null(flag)) |> select(id);",
    "t |> sort(id) |> limit(1);\nt |> agg(n: count());",
    "t |> filter(contains(name, \"a\") and not is_null(v)) |> sort(name, id) |> select(id, name);",
    "t |> agg(c: corr(v, id));",
]
for k, q in enumerate(QS):
    src = H + q + "\n"
    n_rc, n_out, _ = native(src)
    got, err = comp_run(src)
    check(n_rc == 0 and got == ("ok", n_out) and "\n" in n_out, f"run parity q{k}", err or f"native_rc={n_rc}")
ERRS = [
    ("division by zero", H + "t |> mutate(z: id / 0) |> select(z);\n"),
    ("missing file", 'table m(a: i64) from "nope.csv";\nm |> limit(1);\n'),
]
for label, src in ERRS:
    n_rc, _, n_err = native(src)
    got, err = comp_run(src)
    if label == "missing file":
        # the path prefix and the OS error code differ between native and WASI, so compare the stable parts
        g = got[1] if got else ""
        ok = n_rc == 1 and got is not None and got[0] == "err" and g.startswith("runtime error: cannot read") and "nope.csv" in g and "No such file or directory" in g and "No such file or directory" in n_err
    else:
        ok = n_rc == 1 and got is not None and got[0] == "err" and got[1].replace(d, "D").strip() == n_err.strip()
    check(ok, f"run error matches native: {label}", err or f"{got}")
got, err = comp_run(H + "t |> filter(zz > 1);\n")
check(got is not None and got[0] == "err" and "E0" in got[1], "run on an invalid program returns err with a diagnostic code", err or got[1][:80])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
