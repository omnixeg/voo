import json, os, subprocess, sys
BIN = sys.argv[1]
HERE = os.path.dirname(os.path.abspath(__file__))
SERVER = os.path.join(HERE, "..", "agent", "mcp_server.py")
TOOLS = json.load(open(os.path.join(HERE, "..", "agent", "voo-tools.json")))["tools"]
bad = 0
def check(ok, label):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, flush=True)
def talk(lines, extra=None):
    inp = "\n".join(l if isinstance(l, str) else json.dumps(l) for l in lines) + "\n"
    p = subprocess.run([sys.executable, "-I", SERVER], input=inp, capture_output=True, text=True, timeout=60, env={**os.environ, "VOO_BIN": BIN, **(extra or {})})
    return p, [json.loads(l) for l in p.stdout.splitlines() if l.strip()]
def rpc(i, method, params=None):
    m = {"jsonrpc": "2.0", "id": i, "method": method}
    if params is not None:
        m["params"] = params
    return m
def call(i, name, args):
    return rpc(i, "tools/call", {"name": name, "arguments": args})
def text(x):
    return x["result"]["content"][0]["text"]
DECL = 'table t(a: i64) from "t.csv";\n'
p, o = talk([rpc(1, "initialize", {}), {"jsonrpc": "2.0", "method": "notifications/initialized"}, rpc(2, "ping"), rpc(3, "tools/list")])
check(p.returncode == 0 and len(o) == 3, "clean exit; a notification gets no reply (3 replies for 3 requests)")
check(o[0]["result"]["capabilities"] == {"tools": {}} and o[0]["result"]["serverInfo"]["name"] == "voo-mcp" and "protocolVersion" in o[0]["result"], "initialize returns protocolVersion, tools capability and serverInfo")
check(o[1]["result"] == {}, "ping returns an empty result")
listed = o[2]["result"]["tools"]
check([t["name"] for t in listed] == [t["name"] for t in TOOLS], "tools/list names match voo-tools.json, in order")
check(all(t["inputSchema"]["required"] == ["source"] and "source" in t["inputSchema"]["properties"] for t in listed), "every tool requires a source")
only_run = "files" in [t for t in listed if t["name"] == "voo_run"][0]["inputSchema"]["properties"] and all("files" not in t["inputSchema"]["properties"] for t in listed if t["name"] != "voo_run")
check(only_run, "only voo_run accepts files")
p, o = talk([call(1, "voo_check", {"source": DECL + 't |> filter(a = 1);\n'}), call(2, "voo_check", {"source": DECL + 't |> filter(a == 1);\n'})])
j1 = json.loads(text(o[0])); j2 = json.loads(text(o[1]))
check(j1["ok"] is False and j1["diagnostics"][0]["code"] == "E0100" and j1["file"] == "program.voo" and "/tmp" not in text(o[0]), "voo_check: the diagnostic is returned, the file is program.voo and no host path leaks")
check(j2["ok"] is True and o[1]["result"]["isError"] is False, "voo_check: a valid program gives ok")
p, o = talk([call(1, "voo_fix", {"source": DECL + 't |> limit(1)\n'}), call(2, "voo_fix", {"source": DECL + 't |> filter(a = 1);\n'})])
check(text(o[0]).rstrip().endswith("t |> limit(1);"), "voo_fix: inserts the missing ;")
check(text(o[1]).rstrip().endswith("t |> filter(a = 1);"), "voo_fix: does not apply a MaybeIncorrect fix")
p, o = talk([call(1, "voo_run", {"source": DECL + 't |> filter(a >= 2);\n', "files": {"t.csv": "a\n1\n2\n3\n"}}), call(2, "voo_run", {"source": DECL + 't |> filter(a >= 2);\n'})])
check(text(o[0]) == "a\n2\n3\n" and o[0]["result"]["isError"] is False, "voo_run: attached files are used and the rows come back")
check(o[1]["result"]["isError"] is True and "not passed in `files`" in text(o[1]) and "/tmp" not in text(o[1]), "voo_run: a program whose file was not passed is refused with an error result and no host path")
import tempfile
sent_dir = tempfile.mkdtemp(prefix="voo-mcp-sentinel-")
sentinel = os.path.join(sent_dir, "target.csv")
open(sentinel, "w").write("UNTOUCHED")
for nm in ("../x.csv", "/etc/passwd", "a/b.csv", ".hidden", "", "a\\b", sentinel, "../../../../../../.." + sentinel):
    p, o = talk([call(1, "voo_run", {"source": DECL + "t |> limit(1);\n", "files": {nm: "OVERWRITTEN"}})])
    r0 = o[0].get("result") if o else None
    check(bool(r0) and r0.get("isError") is True and "invalid file name" in r0["content"][0]["text"], f"voo_run: file name {nm!r} is rejected")
check(open(sentinel).read() == "UNTOUCHED", "no file outside the temp directory was written (an absolute name pointing at a planted file left it untouched)")
wdir = tempfile.mkdtemp(prefix="voo-mcp-write-")
keep = os.path.join(wdir, "existing.csv")
open(keep, "w").write("KEEP\n")
newfile = os.path.join(wdir, "created.csv")
FILES = {"t.csv": "a\n1\n2\n"}
def runp(src):
    return talk([call(1, "voo_run", {"source": src, "files": FILES})])[1][0]["result"]
for label, src, target in (
    ("direct write to an existing absolute path", DECL + 't |> write("%s");\n' % keep, keep),
    ("write through let", DECL + 'let x = t |> limit(1);\nx |> write("%s");\n' % newfile, newfile),
    ("write as the second of two statements", DECL + 't |> limit(1);\nt |> write("%s");\n' % newfile, newfile),
    ("write with a relative path that climbs out", DECL + 't |> write("../../../../../../..%s");\n' % newfile, newfile),
):
    r = runp(src)
    check(r["isError"] is True and "refused" in r["content"][0]["text"], f"voo_run refuses a program with a write stage: {label}")
check(open(keep).read() == "KEEP\n" and not os.path.exists(newfile), "no write stage created or changed a file outside the temp directory")
r = runp(DECL + 't |> filter(a > 0) |> limit(1);\n')
check(r["isError"] is False and r["content"][0]["text"] == "a\n1\n", "a program without a write stage still runs")
r = talk([call(1, "voo_check", {"source": DECL + 't |> write("%s");\n' % newfile})])[1][0]["result"]
check(r["isError"] is False and json.loads(r["content"][0]["text"])["ok"] is True and not os.path.exists(newfile), "voo_check still accepts a write program and writes nothing")
rdir = tempfile.mkdtemp(prefix="voo-mcp-read-")
secret = os.path.join(rdir, "secret.csv")
open(secret, "w").write("a\nSECRET\n")
def reads(path, files=None):
    src = 'table t(a: str) from "%s";\nt |> limit(1);\n' % path
    r = talk([call(1, "voo_run", {"source": src, "files": files or {}})])[1][0]["result"]
    return r
for label, path in (("an absolute path", secret), ("a climbing path", "../../../../../../.." + secret), ("a nested path", "sub/secret.csv"), ("a plain name that was not passed in files", "secret.csv"), ("a name with an escaped quote that was not passed", 'a\\"b.csv')):
    r = reads(path)
    check(r["isError"] is True and "refused" in r["content"][0]["text"] and "SECRET" not in r["content"][0]["text"], f"voo_run refuses to read {label}, and the planted secret is not returned")
r = reads("a.csv", {"a.csv": "a\nhello\n"})
check(r["isError"] is False and r["content"][0]["text"] == "a\nhello\n", "a plain name that was passed in files is read")
two = 'table t(a: i64) from "t.csv";\ntable u(a: i64) from "u.csv";\nt |> limit(1);\nu |> limit(1);\n'
r = talk([call(1, "voo_run", {"source": two, "files": {"t.csv": "a\n1\n", "u.csv": "a\n2\n"}})])[1][0]["result"]
check(r["isError"] is False and "1" in r["content"][0]["text"] and "2" in r["content"][0]["text"], "two tables reading two attached files both run")
unused = 'table t(a: i64) from "t.csv";\ntable u(a: i64) from "%s";\nt |> limit(1);\n' % secret
r = talk([call(1, "voo_run", {"source": unused, "files": {"t.csv": "a\n3\n"}})])[1][0]["result"]
check(r["isError"] is False and r["content"][0]["text"] == "a\n3\n" and "SECRET" not in r["content"][0]["text"], "an unused declared table with a hostile path is neither read nor refused")
RUN_OK = DECL + 't |> filter(a >= 2);\n'
p, o = talk([call(1, "voo_run", {"source": RUN_OK, "files": {"t.csv": "a\n1\n2\n3\n"}}), rpc(2, "ping")], extra={"VOO_MCP_MEMORY_MB": "1"})
check(o[0]["result"]["isError"] is True and "resource limit" in text(o[0]) and "a\n2" not in text(o[0]), "a 1 MB memory limit stops the program, and the error names the limit")
check(o[1]["result"] == {} and p.returncode == 0, "the server keeps serving after a program was stopped by a limit")
p, o = talk([call(1, "voo_run", {"source": "this is not a program", "files": {}})])
check(o[0]["result"]["isError"] is True and "cannot plan" in text(o[0]) and "/tmp" not in text(o[0]), "a program that cannot be planned is refused with its diagnostics and no host path")
p, o = talk([call(1, "voo_check", {"source": DECL, "files": {"t.csv": "a\n"}}), call(2, "voo_check", {"source": 5}), call(3, "voo_check", {}), call(4, "voo_run", {"source": DECL, "files": {"t.csv": 5}})])
check(all(x["result"]["isError"] is True for x in o), "bad arguments give error results, not crashes")
p, o = talk([rpc(1, "tools/call", {"name": "nope", "arguments": {"source": ""}}), rpc(2, "no/such"), "not json", {"id": 9}, rpc(3, "ping")])
codes = [o[0]["error"]["code"], o[1]["error"]["code"], o[2]["error"]["code"], o[3]["error"]["code"]]
check(codes == [-32602, -32601, -32700, -32600] and o[4]["result"] == {}, "unknown tool, unknown method, malformed JSON and a non-request give JSON-RPC errors and the server keeps going")
check(p.returncode == 0 and all(set(x) <= {"jsonrpc", "id", "result", "error"} for x in o), "the server exits cleanly and writes only protocol messages to stdout")
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
