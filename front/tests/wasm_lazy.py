import os, shutil, subprocess, sys, tempfile
WASM, NATIVE = sys.argv[1], sys.argv[2]
d = tempfile.mkdtemp(prefix="voo-wl-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
N = 4000
def write(name, edit=None):
    with open(f"{d}/{name}", "w") as f:
        f.write("id,a,b,c,e\n")
        for i in range(N):
            a = i % 11
            e = str(i % 7 - 3)
            if edit and i == edit: e = "oops"
            f.write(f"{i},{a},{i * 0.5},w{i % 5},{e}\n")
write("ok.csv"); write("bad_rej.csv", edit=50)   # row 50 has a = 50 % 11 = 6 -> kept by a > 3
write("bad_rej.csv", edit=44)                      # row 44 has a = 0 -> rejected by a > 3
write("bad_kept.csv", edit=50)                     # row 50 has a = 6 -> kept
DECL = 'table t(id: u64, a: i64, b: f64, c: str, e: i64) from "{}";\n'
Q = "t |> filter(a > 3) |> agg(n: count(), sb: sum(b), se: sum(e));"
def run(engine, fn, lazy):
    with open(f"{d}/q.voo", "w") as f: f.write(DECL.format(fn) + Q + "\n")
    if engine == "native":
        env = {k: v for k, v in os.environ.items() if not k.startswith("VOO_")}
        if lazy: env["VOO_LAZY_VALIDATE"] = "1"
        cmd = [NATIVE, "run", "q.voo"]
    else:
        env = os.environ.copy()
        cmd = ["wasmtime", "run", "--dir", "."] + (["--env", "VOO_LAZY_VALIDATE=1"] if lazy else []) + [WASM, "run", "q.voo"]
    r = subprocess.run(cmd, capture_output=True, cwd=d, env=env, timeout=300)
    return r.returncode, r.stdout, r.stderr.decode(errors="replace")
for fn in ("ok.csv", "bad_rej.csv", "bad_kept.csv"):
    for lazy in (False, True):
        n = run("native", fn, lazy); w = run("wasm", fn, lazy)
        mode = "lazy" if lazy else "strict"
        check(n[0] == w[0] and n[1] == w[1], f"wasm equals native: {fn}, {mode}", f"native_rc={n[0]} wasm_rc={w[0]}")
n = run("native", "bad_rej.csv", True); w = run("wasm", "bad_rej.csv", True)
check(w[0] == 0 and n[0] == 0 and w[1].startswith(b"n,sb,se"), "wasm lazy loads the file with a bad value in a rejected row", w[2][:60])
s = run("wasm", "bad_rej.csv", False)
check(s[0] == 1 and "oops" in s[2], "control: wasm strict rejects that same file", s[2].strip()[:70])
k = run("wasm", "bad_kept.csv", True)
check(k[0] == 1 and "oops" in k[2], "wasm lazy still reports a bad value in a kept row", k[2].strip()[:70])
shutil.rmtree(d)
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
