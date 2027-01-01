import json, os, subprocess, sys, tempfile
BIN = sys.argv[1]
d = tempfile.mkdtemp(prefix="voo-lh-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label, extra=""):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, extra, flush=True)
H = 'table t(a: i64, b: i64, s: str) from "t.csv";\n'
def chk(src, flag="--json"):
    p = f"{d}/q.voo"; open(p, "w", encoding="utf-8").write(src)
    return subprocess.run([BIN, "check", flag, p], capture_output=True, text=True).stdout
def diags(src):
    return json.loads(chk(src).splitlines()[0])["diagnostics"]
def ok_after_fix(src, dg):
    b = src.encode(); s, e = dg["fix"]["span"]["start"], dg["fix"]["span"]["end"]
    out = (b[:s] + dg["fix"]["replacement"].encode() + b[e:]).decode()
    return json.loads(chk(out).splitlines()[0])["ok"], out
CASES = [
    ("t |> filter(a > 1 && b < 5);", "&&", "and"),
    ("t |> filter(a > 1 || b < 5);", "||", "or"),
    ("t |> filter(s == \"x\" && not (b < 5));", "&&", "and"),
    ("t |> filter(a > 1 and b < 5 || a == 0);", "||", "or"),
]
for q, op, word in CASES:
    src = H + q + "\n"
    dg = diags(src)
    check(len(dg) == 1 and dg[0]["code"] == "E0001" and dg[0]["message"] == f"unexpected `{op}`", f"exactly one E0001 for {op}: {q}")
    check(len(dg[0]["notes"]) == 1 and f"`{word}`" in dg[0]["notes"][0], f"note names `{word}`: {q}")
    fx = dg[0]["fix"]
    check(fx is not None and fx["applicability"] == "MaybeIncorrect" and fx["replacement"] == word, f"MaybeIncorrect fix to {word}: {q}")
    good, fixed = ok_after_fix(src, dg[0]) if fx else (False, "")
    check(good, f"program is valid after the fix: {q}")
    check(chk(src, "--fix") == src, f"check --fix leaves the source unchanged: {q}")
both = diags(H + "t |> filter(a > 1 && b < 5 || a == 0);\n")
check(len(both) == 2 and [x["code"] for x in both] == ["E0001", "E0001"], "two operators give two diagnostics")
lone = diags(H + "t |> filter(a > 1 & b < 5);\n")
check(lone and lone[0]["code"] == "E0001" and lone[0]["fix"] is None and len(lone[0]["notes"]) == 1, "lone & has a note and no fix")
for q in ("t |> filter(a > 1 and b < 5);", "t |> filter(a > 1 or b < 5);", "t |> filter(not (a > 1));", "t |> filter(a != 1 and b != 2);"):
    check(json.loads(chk(H + q + "\n").splitlines()[0])["ok"], f"correct form still passes: {q}")
pipe = diags(H + "t | filter(a > 1);\n")
check(len(pipe) == 1 and pipe[0]["fix"] and pipe[0]["fix"]["applicability"] == "MachineApplicable", "lone | still has its MachineApplicable |> fix")
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
