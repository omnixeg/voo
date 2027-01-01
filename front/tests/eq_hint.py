import json, os, subprocess, sys, tempfile
BIN = sys.argv[1]
d = tempfile.mkdtemp(prefix="voo-eq-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
H = 'table t(region: str, qty: i64, price: f64) from "t.csv";\n'
def chk(src, flag="--json"):
    p = f"{d}/q.voo"; open(p, "w", encoding="utf-8").write(src)
    r = subprocess.run([BIN, "check", flag, p], capture_output=True, text=True)
    return r.stdout
def diags(src):
    return json.loads(chk(src).splitlines()[0])["diagnostics"]
def fixed_ok(src, dg):
    b = src.encode(); s, e = dg["fix"]["span"]["start"], dg["fix"]["span"]["end"]
    assert b[s:e] == b"=", b[s:e]
    out = (b[:s] + dg["fix"]["replacement"].encode() + b[e:]).decode()
    return json.loads(chk(out).splitlines()[0])["ok"]
WITH_FIX = [
    ('filter(region = "north")', "==", "equality"),
    ('filter(qty > 1 and region = "north")', "==", "equality"),
    ('mutate(total = price * qty)', ":", "name an output column"),
    ('group(region) |> agg(total = sum(qty))', ":", "name an output column"),
]
for call, repl, word in WITH_FIX:
    src = H + f"t |> {call};\n"
    dg = diags(src)
    check(len(dg) == 1 and dg[0]["code"] == "E0100" and dg[0]["message"] == "expected `)`, found `=`", f"single code and message: {call}")
    check(len(dg[0]["notes"]) == 1 and word in dg[0]["notes"][0], f"note mentions '{word}': {call}")
    fx = dg[0]["fix"]
    check(fx is not None and fx["applicability"] == "MaybeIncorrect" and fx["replacement"] == repl, f"MaybeIncorrect fix to {repl}: {call}")
    check(fx is not None and fixed_ok(src, dg[0]), f"program is valid after applying the fix: {call}")
    check(chk(src, "--fix") == src, f"check --fix leaves the source unchanged: {call}")
for call in ('sort(region = "a")', 'limit(n = 3)'):
    dg = diags(H + f"t |> {call};\n")
    check(len(dg) == 1 and dg[0]["code"] == "E0100" and len(dg[0]["notes"]) == 1 and dg[0]["fix"] is None, f"generic note and no fix: {call}")
for call in ('filter(region == "north")', 'mutate(total: price * qty)', 'group(region) |> agg(total: sum(qty))'):
    check(json.loads(chk(H + f"t |> {call};\n").splitlines()[0])["ok"], f"correct form still passes: {call}")
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
