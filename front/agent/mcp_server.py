import json, os, shutil, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = json.load(open(os.path.join(HERE, "voo-tools.json")))["tools"]
BIN = os.environ.get("VOO_BIN", "voo")
MAX_OUT = 200000
MAX_FILES_BYTES = 5_000_000
TIMEOUT = 30
CPU_SECONDS = int(os.environ.get("VOO_MCP_CPU_SECONDS", "60"))
MEMORY_MB = int(os.environ.get("VOO_MCP_MEMORY_MB", "2048"))

def limits():
    import resource
    resource.setrlimit(resource.RLIMIT_CPU, (CPU_SECONDS, CPU_SECONDS))
    resource.setrlimit(resource.RLIMIT_AS, (MEMORY_MB * 1024 * 1024, MEMORY_MB * 1024 * 1024))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))

def died_of_limit(r):
    return r.returncode is not None and (r.returncode < 0 or r.returncode in (137, 152))

class RpcError(Exception):
    def __init__(self, code, message):
        self.code, self.message = code, message

def tool_list():
    out = []
    for t in TOOLS:
        props = dict(t["parameters"]["properties"])
        if t["name"] == "voo_run":
            props["files"] = {"type": "object", "additionalProperties": {"type": "string"},
                              "description": "Map of file name to text, written next to the program, for example {\"t.csv\": \"a,b\\n1,2\\n\"}. Names must be plain file names."}
        out.append({"name": t["name"], "description": t["description"], "inputSchema": {"type": "object", "required": ["source"], "properties": props}})
    return out

def text_result(text, is_error=False):
    return {"content": [{"type": "text", "text": text}], "isError": is_error}

import re
SCAN = re.compile(r'^\s*-> Scan \S+ from "((?:[^"\\]|\\.)*)" \[')

def bad_name(n):
    return (not isinstance(n, str)) or n == "" or len(n) > 100 or "/" in n or "\\" in n or n.startswith(".") or "\x00" in n

def call_tool(name, args):
    tool = next((t for t in TOOLS if t["name"] == name), None)
    if tool is None:
        raise RpcError(-32602, f"unknown tool {name}")
    if not isinstance(args, dict) or not isinstance(args.get("source"), str):
        return text_result("argument `source` must be a string", True)
    files = args.get("files") or {}
    if name != "voo_run" and files:
        return text_result("`files` is only accepted by voo_run", True)
    if not isinstance(files, dict):
        return text_result("`files` must be an object of file name to text", True)
    total = 0
    for n, body in files.items():
        if bad_name(n):
            return text_result(f"invalid file name {n!r}: use a plain file name without a path", True)
        if not isinstance(body, str):
            return text_result(f"file {n!r} must be text", True)
        total += len(body)
    if total > MAX_FILES_BYTES:
        return text_result("files are too large", True)
    d = tempfile.mkdtemp(prefix="voo-mcp-")
    try:
        prog = os.path.join(d, "program.voo")
        open(prog, "w", encoding="utf-8").write(args["source"])
        for n, body in files.items():
            open(os.path.join(d, n), "w", encoding="utf-8", newline="").write(body)
        if name == "voo_run":
            try:
                pl = subprocess.run([BIN, "plan", prog], capture_output=True, text=True, timeout=TIMEOUT, cwd=d, preexec_fn=limits)
            except (subprocess.TimeoutExpired, OSError) as e:
                return text_result(f"cannot plan the program: {type(e).__name__}", True)
            if died_of_limit(pl) and not pl.stdout.strip():
                return text_result(f"stopped: planning the program exceeded a resource limit ({CPU_SECONDS} s of CPU or {MEMORY_MB} MB of memory) or crashed.", True)
            if pl.returncode != 0:
                msg = (pl.stdout + pl.stderr).replace(d + os.sep, "").replace(d, "")
                return text_result("cannot plan the program:\n" + msg[:MAX_OUT], True)
            if any(l.lstrip().startswith("Write ") for l in pl.stdout.splitlines()):
                return text_result("refused: the program contains a `write` stage. voo_run returns the result as text and never writes files; remove the `write` stage.", True)
            for l in pl.stdout.splitlines():
                m = SCAN.match(l)
                if not m and "-> Scan " in l:
                    return text_result("refused: the plan has a table scan that could not be read safely.", True)
                if m:
                    path = m.group(1).replace('\\"', '"').replace("\\\\", "\\")
                    if bad_name(path) or path not in files:
                        return text_result(f"refused: the program reads {path!r}, which was not passed in `files`. voo_run only reads files given in `files`, by plain name.", True)
        cmd = [BIN if a == "voo" else a.replace("{file}", prog) for a in tool["command"]]
        try:
            r = subprocess.run(cmd, capture_output=True, text=True, timeout=TIMEOUT, cwd=d, preexec_fn=limits)
        except subprocess.TimeoutExpired:
            return text_result(f"timed out after {TIMEOUT} seconds", True)
        except OSError as e:
            return text_result(f"cannot start the voo binary ({BIN}): {e}", True)
        if died_of_limit(r) and not r.stdout.strip():
            return text_result(f"stopped: the program exceeded a resource limit ({CPU_SECONDS} s of CPU or {MEMORY_MB} MB of memory) or crashed.", True)
        out = r.stdout + (("\n" + r.stderr) if r.stderr.strip() else "")
        out = out.replace(d + os.sep, "").replace(d, "")
        if len(out) > MAX_OUT:
            out = out[:MAX_OUT] + "\n[output truncated]"
        is_err = name == "voo_run" and (r.returncode != 0 or out.startswith("runtime error"))
        return text_result(out, is_err)
    finally:
        shutil.rmtree(d, ignore_errors=True)

def handle(msg):
    if not isinstance(msg, dict) or msg.get("jsonrpc") != "2.0" or "method" not in msg:
        raise RpcError(-32600, "not a JSON-RPC 2.0 request")
    method, params = msg["method"], msg.get("params") or {}
    if method == "initialize":
        return {"protocolVersion": "2024-11-05", "capabilities": {"tools": {}},
                "serverInfo": {"name": "voo-mcp", "version": "0.0.1"}}
    if method == "ping":
        return {}
    if method == "tools/list":
        return {"tools": tool_list()}
    if method == "tools/call":
        return call_tool(params.get("name"), params.get("arguments"))
    raise RpcError(-32601, f"method not found: {method}")

def main():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            reply = {"jsonrpc": "2.0", "id": None, "error": {"code": -32700, "message": "parse error"}}
            sys.stdout.write(json.dumps(reply) + "\n")
            sys.stdout.flush()
            continue
        is_note = isinstance(msg, dict) and "id" not in msg
        try:
            result = handle(msg)
            reply = None if is_note else {"jsonrpc": "2.0", "id": msg.get("id"), "result": result}
        except RpcError as e:
            reply = None if is_note else {"jsonrpc": "2.0", "id": msg.get("id") if isinstance(msg, dict) else None, "error": {"code": e.code, "message": e.message}}
        except Exception as e:
            reply = None if is_note else {"jsonrpc": "2.0", "id": msg.get("id") if isinstance(msg, dict) else None, "error": {"code": -32603, "message": f"internal error: {type(e).__name__}"}}
        if reply is not None:
            sys.stdout.write(json.dumps(reply) + "\n")
            sys.stdout.flush()

if __name__ == "__main__":
    main()
