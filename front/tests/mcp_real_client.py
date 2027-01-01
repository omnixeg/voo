import asyncio, json, os, sys
try:
    from mcp import ClientSession
    from mcp.client.stdio import StdioServerParameters, stdio_client
except ImportError:
    print("SKIP the official mcp client library is not installed (pip install mcp in a separate virtual environment to run this test)")
    sys.exit(0)
BIN = sys.argv[1]
HERE = os.path.dirname(os.path.abspath(__file__))
SERVER = os.path.join(HERE, "..", "agent", "mcp_server.py")
DECL = 'table t(a: i64) from "t.csv";\n'
bad = 0
def check(ok, label):
    global bad
    bad += not ok
    print("PASS" if ok else "FAIL", label, flush=True)
async def main():
    params = StdioServerParameters(command=sys.executable, args=["-I", SERVER], env={"VOO_BIN": BIN, "PATH": os.environ.get("PATH", "")})
    async with stdio_client(params) as (read, write):
        async with ClientSession(read, write) as s:
            init = await s.initialize()
            check(getattr(getattr(init, "server_info", None), "name", None) == "voo-mcp", "the official client initializes against the server")
            await s.send_ping()
            check(True, "the official client can ping it")
            tools = await s.list_tools()
            check([t.name for t in tools.tools] == ["voo_check", "voo_fix", "voo_run"], "the official client lists the three tools")
            check("files" in tools.tools[2].input_schema["properties"], "voo_run advertises its files argument")
            r = await s.call_tool("voo_check", {"source": DECL + "t |> filter(a = 1);\n"})
            j = json.loads(r.content[0].text)
            check(r.is_error is False and j["ok"] is False and j["diagnostics"][0]["code"] == "E0100" and j["diagnostics"][0]["fix"]["applicability"] == "MaybeIncorrect", "voo_check through the official client returns the E0100 diagnostic with its fix")
            r = await s.call_tool("voo_fix", {"source": DECL + "t |> limit(1)\n"})
            check(r.content[0].text.rstrip().endswith("t |> limit(1);"), "voo_fix through the official client inserts the missing semicolon")
            r = await s.call_tool("voo_run", {"source": DECL + "t |> filter(a >= 2);\n", "files": {"t.csv": "a\n1\n2\n3\n"}})
            check(r.is_error is False and r.content[0].text == "a\n2\n3\n", "voo_run through the official client runs a program on an attached file")
            r = await s.call_tool("voo_run", {"source": DECL + 't |> write("/tmp/voo_real_client_probe.csv");\n', "files": {"t.csv": "a\n1\n"}})
            check(r.is_error is True and "refused" in r.content[0].text and not os.path.exists("/tmp/voo_real_client_probe.csv"), "a write program is refused through the official client and no file is written")
            r = await s.call_tool("voo_run", {"source": 'table t(a: str) from "/etc/hostname";\nt |> limit(1);\n', "files": {}})
            check(r.is_error is True and "refused" in r.content[0].text, "a read outside files is refused through the official client")
            try:
                await s.call_tool("no_such_tool", {"source": ""})
                check(False, "an unknown tool is an error")
            except Exception as e:
                check(type(e).__name__ == "MCPError", "an unknown tool raises MCPError in the official client")
asyncio.run(main())
print("TOTAL FAILURES", bad)
sys.exit(1 if bad else 0)
