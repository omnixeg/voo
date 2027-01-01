import json, os, subprocess, sys, tempfile
BIN = sys.argv[1]
HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = {t["name"]: t for t in json.load(open(os.path.join(HERE, "..", "agent", "voo-tools.json")))["tools"]}
d = tempfile.mkdtemp(prefix="voo-at-", dir=os.path.expanduser("~/.cache"))
bad = 0
def check(ok, label):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, flush=True)
def cmd(name, path):
    return [BIN if a == "voo" else a.replace("{file}", path) for a in TOOLS[name]["command"]]
def put(name, text):
    p = os.path.join(d, name)
    open(p, "w").write(text)
    return p
DECL = 'table t(a: i64, b: str) from "t.csv";\n'
open(os.path.join(d, "t.csv"), "w").write("a,b\n1,x\n2,y\n3,x\n")
check(set(TOOLS) == {"voo_check", "voo_fix", "voo_run"}, "the file defines exactly voo_check, voo_fix and voo_run")
for name, t in TOOLS.items():
    check(t["command"][0] == "voo" and any("{file}" in a for a in t["command"]) and t["parameters"]["required"] == ["source"], f"{name}: command starts with voo, has a file slot, takes a source")
bad_p = put("bad.voo", DECL + 't |> filter(a = 2);\n')
r = subprocess.run(cmd("voo_check", bad_p), capture_output=True, text=True)
j = json.loads(r.stdout.strip().splitlines()[0])
check(r.returncode == 1 and j["ok"] is False and j["diagnostics"][0]["code"] == "E0100", "voo_check: exit code 1 and an E0100 diagnostic for a single =")
ok_p = put("ok.voo", DECL + 't |> filter(a >= 2);\n')
r = subprocess.run(cmd("voo_check", ok_p), capture_output=True, text=True)
check(r.returncode == 0 and json.loads(r.stdout.strip().splitlines()[0])["ok"] is True, "voo_check: exit code 0 and ok for a valid program")
semi = DECL + 't |> filter(a == 2)\n'
semi_p = put("semi.voo", semi)
r = subprocess.run(cmd("voo_fix", semi_p), capture_output=True, text=True)
check(r.returncode == 0 and r.stdout.rstrip().endswith("t |> filter(a == 2);") and open(semi_p).read() == semi, "voo_fix: inserts the missing ; on standard output and leaves the file unchanged")
r = subprocess.run(cmd("voo_fix", bad_p), capture_output=True, text=True)
check(r.stdout == DECL + 't |> filter(a = 2);\n', "voo_fix: does not apply a MaybeIncorrect fix")
r = subprocess.run(cmd("voo_run", ok_p), capture_output=True, text=True)
check(r.returncode == 0 and r.stdout == "a,b\n2,y\n3,x\n", "voo_run: prints the rows as CSV")
os.makedirs(os.path.join(d, "empty"))
lone = os.path.join(d, "empty", "ok.voo")
open(lone, "w").write(DECL + 't |> filter(a >= 2);\n')
r = subprocess.run(cmd("voo_run", lone), capture_output=True, text=True)
out = r.stdout + r.stderr
check("runtime error:" in out and "t.csv" in out, "voo_run: a missing CSV is reported as a runtime error with the file name")
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
