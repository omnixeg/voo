import os, subprocess, sys, tempfile
BIN = sys.argv[1]
d = tempfile.mkdtemp(prefix="voo-nd-", dir=os.path.expanduser("~/.cache"))
open(f"{d}/t.csv", "w").write("id,note,n\n1,rush,5\n2,,\n3,  ,7\n4,gift,\n")
H = 'table t(id: u64, note: str, n: i64) from "t.csv";\n'
bad = 0
def run(q):
    open(f"{d}/q.voo", "w").write(H + q + "\n")
    r = subprocess.run([BIN, "run", f"{d}/q.voo"], capture_output=True, text=True, cwd=d)
    return r.returncode, r.stdout.strip().split("\n")[1:]
def check(ok, label):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, flush=True)
rc, rows = run("t |> filter(is_null(note));")
check(rc == 0 and rows == [], "is_null on a string column is valid and matches no row (an empty string field is not null)")
rc, rows = run('t |> filter(note == "");')
check(rc == 0 and rows == ["2,,"], "note == \"\" finds exactly the empty string field")
rc, rows = run('t |> filter(trim(note) == "");')
check(rc == 0 and rows == ["2,,", "3,  ,7"], "trim(note) == \"\" also finds the whitespace-only field")
rc, rows = run("t |> filter(is_null(n));")
check(rc == 0 and rows == ["2,,", "4,gift,"], "is_null on an integer column matches the empty fields")
rc, rows = run("t |> mutate(c: coalesce(n, 0)) |> select(id, c);")
check(rc == 0 and rows == ["1,5", "2,0", "3,7", "4,0"], "coalesce fills empty integer fields")
rc, rows = run('t |> mutate(c: coalesce(note, "none")) |> select(id, c);')
check(rc == 0 and rows == ["1,rush", "2,", "3,  ", "4,gift"], "coalesce never fills a string column (nothing is null there)")
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
