# Reaching web apps and agents: what exists, what does not

Facts below were measured or read from the repo on 2026-12-31 (commit a58bfe3 code). Nothing here is a benchmark of browser performance: no browser build has been run.

## What exists today

| Surface | State | Evidence |
|---|---|---|
| Native CLI `voo check / plan / run` | works, Linux tested | 1,345,360 bytes (release build with the huge-page allocator) |
| Wasm command build (wasm32-wasip1) | works under wasmtime; parity suite `wasm_parity.py` passes | 712,849 bytes |
| WIT component `voo:engine@0.1.0` (`front/wasm-component/wit/engine.wit`) | validated, 75 checks in `wit_component.py` | exports `check(source) -> list<diagnostic>` and `run(source, base-dir) -> result<string, string>` (CSV text) |
| C library + Arrow C stream / PyCapsule export | works, tested under glibc heap checking | `libvoo_front.so` 1,290,704 bytes |
| Python wheel (host and manylinux_2_28) | works on Linux | `front/python/` |
| Agent diagnostics `voo check --json` | works | sample below |

`check --json` for a query that uses an unknown column:

```
{"version":1,"file":"q.voo","ok":false,"error_count":1,"diagnostics":[{"code":"E0201","severity":"error","message":"unknown column `b`","span":{"start":42,"end":43,"line":2,"col":13,"end_line":2,"end_col":14},"notes":["available columns: a"],"fix":null}]}
```

Diagnostics carry a code, a span, notes with the available columns, and an optional fix, which suits tool use by agents.

## What does not exist

- No browser build or JavaScript/npm package. The `wasm32-unknown-unknown` target is installed on this machine but nothing has been built for it.
- The WIT `run` takes a `base-dir` and reads files. The Rust API now has `voo_front::run_in_memory(source, files)`, which runs on file contents passed in memory with no disk access (see PHASE2.md), and the WIT component now exports it as `run-files(source, files)`. It runs under wasmtime and, transpiled with `jco` 1.44.0, from Node (`runFiles` equals the native disk run; see PHASE2.md). In headless Chrome 158 the component matched the native output on a 5-row input (`front/tests/browser_chrome.sh`) and on 1M rows (44.5 MB; four queries in 174-395 ms, 1.06x-1.38x of native single-thread time, one run; see PHASE2.md); there is no other-browser, worker, memory-limit or bundler test and no npm package yet; the transpiled output is 209,864 bytes of JavaScript plus a 718,746-byte core Wasm module and imports WASI shims.
- The Wasm build reads the whole file with the serial path (the parallel read is Unix-only) and uses no threads.
- No server mode, no language server, no playground. A small MCP-style stdio server exists as a file (`front/agent/mcp_server.py`, see "MCP-style server" below); a real client (opencode 2.4.5) has started it and listed its tools, but a `tools/call` through a client was not shown (see "Tried with a real client" below). Tool definitions and a JSON Schema for `check --json` exist as files only (see "Agent-facing files" below); nothing has been tried with an agent framework.
- No macOS or Windows binaries or wheels.
- No browser performance numbers of any kind.

## Candidate next steps (not started; each would need a gate set before it runs)

1. A `run`-style entry point that takes CSV bytes and returns CSV or an Arrow IPC stream, so a browser or Worker needs no file system. Gate idea: a differential test against the native binary on the same inputs.
2. A JavaScript wrapper over the component or a wasm32-unknown-unknown build, run in a headless browser in CI. Gate idea: results identical to native for the existing example queries; report payload size and load time as measurements, not claims.
3. A small agent-facing description of the language and `check --json` (a tool schema file or MCP wrapper). Gate idea: an LLM-written query set run through `check` to measure how often the first attempt validates, reported as measured. A first measurement exists (one small model, README only, 24 attempts: 19 valid, 18 matched a pandas oracle; see PHASE2.md); a repair loop was measured on 36 attempts: valid answers rose from 23 as written to 28 after `check --fix` and 35 after one retry with the checker message, correct ones from 22 to 26 to 32 (see PHASE2.md).
4. Server mode (HTTP, one endpoint) only if a user needs it.

## About the delegated research

Fifty topic prompts (browser packaging, threads, formats, MCP, agent tooling, benchmarking and others) were run through opencode with a generic model that cannot browse. Its answers came from model memory and contain errors (one example: it described `jco` as a Rust-to-Wasm transpiler, but `jco` transpiles components to JavaScript). They are unverified, were kept outside the repo, and none of their content is used in this document. An earlier attempt to run 54 research subagents returned no results.

## `front/web/` package skeleton (added 2027-01-01)

`front/web/` wraps the jco-transpiled component: `build.sh` transpiles it into `dist/` (about 941 KB), `index.mjs` exports `check(source)` and `runFiles(source, files)` (files is an object from path to text; returns `{ok, csv}` or `{ok, error}`), and `test.mjs <native voo>` runs 9 checks in Node, all passing. `node_modules/`, `dist/` and the lockfile are git-ignored. It is not published anywhere.

Things found while building it: (1) `build.sh` needs the component built first; a component older than the engine silently lacks newer syntax (a component built before mixed sort directions returned `E0205` for `desc(n)` until rebuilt), so the component must be rebuilt after every engine change; (2) my first `index.mjs` had a JavaScript syntax error (`&&` mixed with `??`), caught by `node --check`.

Not done: no bundler, worker, other-browser or size-over-the-wire test for this package; the browser import-map step is only in `tests/browser_chrome.sh`; no CI runs it.


## Agent-facing files (2027-01-01)

`front/agent/check-output.schema.json` is a JSON Schema (draft 2020-12) for the output of `voo check --json`: the keys `version`, `file`, `ok`, `error_count` and `diagnostics`, and for each diagnostic `code`, `severity`, `message`, `span`, `notes` and `fix` (null or an object with `replacement`, `span` and `applicability`). It was written from the output of all 70 files in `front/tests/valid` and `front/tests/invalid` (51 diagnostics, 19 with a fix), so it describes what the checker does today, including that `severity` is always `error`.

`front/agent/voo-tools.json` defines three tools in a generic function-calling shape: `voo_check`, `voo_fix` (prints the source with MachineApplicable fixes applied and does not modify the file) and `voo_run`. Each names the command line that implements it. These are definitions only: there is no server, no MCP wrapper, and nothing here has been tried with an agent framework.

Tests: `front/tests/agent_schema.py` (84 checks: every fixture's real output validates against the schema and its `ok`, `error_count` and exit code agree, the standard-input case, and 12 deliberately corrupted outputs that must be rejected) and `front/tests/agent_tools.py` (10 checks: each command line in the tool file is run exactly as written). The schema test uses a small validator I wrote for the keywords the schema uses (`type`, `const`, `enum`, `required`, `properties`, `additionalProperties`, `items`, `minimum`, `pattern`, `oneOf`, `$ref`); it is not a full JSON Schema implementation, and it refuses to run if the schema uses any other keyword. Seeded bugs: requiring a key the output lacks fails 46 schema checks, forbidding MachineApplicable fails 4, and a drifted `voo_fix` or `voo_run` command fails 2 tool checks each. The tool test checks the commands and their outputs, not the wording of the descriptions, so a description that stops being true would not be caught. Neither file has been measured with a model.

## MCP-style server (2027-01-01)

`front/agent/mcp_server.py` is a stdio server (Python standard library only) that speaks newline-delimited JSON-RPC 2.0 and exposes the three tools of `voo-tools.json`: `initialize`, `ping`, `tools/list` and `tools/call`. Notifications get no reply, unknown methods and tools get JSON-RPC errors, and only protocol messages go to standard output. `voo_run` also accepts a `files` object (file name to text) so a program can be given its CSV files; each call runs in a fresh temporary directory that is deleted afterwards, and host paths are removed from tool output. File names must be plain names: anything with a path separator, a leading dot, an empty name or a NUL is rejected. `voo_run` also refuses any program whose plan contains a `write` stage (it checks the output of `voo plan`, so the word `write` inside a string does not trigger it), because `voo_run` returns the result as text and never needs to write a file. Set `VOO_BIN` to the binary; the default is `voo` on the PATH. Limits: 30 seconds per call, 200,000 characters of output, 5 MB of files.

Test: `front/tests/mcp_server.py` (42 checks) starts the server as a subprocess and speaks the protocol over pipes: the handshake, `tools/list` against `voo-tools.json`, each tool's results, rejected file names, a planted file that a hostile absolute name must not overwrite, bad arguments, malformed input and a clean exit. Seeded bugs: removing the file-name guard fails 9 checks (the 8 bad names and the planted-file check; a direct probe showed an absolute name really overwrote a planted file without the guard), and not scrubbing the temporary path fails 2. Two of my own mistakes while building this are worth recording: my first attempt to disable the guard did not disable it (an `and` inside an `or` chain), and the first version of the test crashed on the first unguarded reply instead of reporting failures, so it looked as if it caught one problem when it caught nine; both are fixed.

Not done (as first written; the read and write restrictions and the resource limits were added in the sections below, which replace the parts of this list about file access and CPU and memory): a `tools/call` through a real client has not been shown (opencode 2.4.5 only completed the handshake and listed the tools), the protocol version string (`2024-11-05`) and the message shapes are from my memory of the protocol and were not checked against its specification, there is no authentication, and the `voo` binary itself runs with the caller's permissions. Do not expose it to untrusted callers.

### Correction to the section above: the `write` stage (2027-01-01)

The section above described the temporary directory as a sandbox and listed only reads as unrestricted. That was incomplete. Probing the plain binary showed that the `write` stage writes to an absolute path, to a relative path that climbs out with `../`, and over an existing file (a planted file containing `KEEP` was overwritten with the query result). Through the server's `voo_run`, a caller could therefore overwrite any file the server's user can write. Fix, in the server only (the engine is unchanged, so `voo run` itself still writes wherever a program says): `voo_run` runs `voo plan` first and refuses a program if any line of the plan starts with `Write`. The test `front/tests/mcp_server.py` now has 7 more checks: a direct `write` to an existing absolute path, a `write` through `let`, a `write` as the second statement, and a climbing relative path are each refused and create or change no file; a program without `write` still runs; `voo_check` still accepts a `write` program and writes nothing. Seeded bug: disabling the refusal fails 6 of the checks. One of them (`voo_check` writes nothing) fails in that run only because earlier unguarded calls had already created the file it looks for, so that failure is a side effect of the order of checks and not evidence about `voo_check`.

Still open: the server does not restrict which files a program may read (a `table` declaration can name any path the server's user can read) and does not limit CPU or memory. Do not expose it to untrusted callers.

### Reads are now restricted too (2027-01-01)

`voo_run` now refuses a program unless every table it scans reads a plain file name that was passed in `files`. It reads the `Scan ... from "path"` lines of `voo plan`, so only tables the query actually scans count: a declared but unused table that names a hostile path is neither read nor refused (checked on the binary). The path is unescaped the way the plan prints it (`\"` and `\\`) before it is compared. If a `Scan` line cannot be parsed, the program is refused; the check fails closed. This replaces the earlier "reads are unrestricted" caveat for `voo_run`. The test now has 8 more checks: an absolute path, a climbing path, a nested path, a plain name that was not passed and a name with an escaped quote are each refused and the planted secret is not returned; a plain name that was passed is read; two attached files for two tables both work; an unused hostile declaration is ignored.

A bug I nearly shipped: my first regex for the plan line treated a backslash wrongly, so for the path `a\"b.csv` the `Scan` line did not match at all, and a line that does not match was skipped, so that path would have bypassed the check (it failed open). The regex is fixed and the check now refuses an unparsable `Scan` line. Seeded bugs: disabling the check fails 6 checks; restoring the old regex and removing the fail-closed line fails exactly the escaped-quote check, so the test sees that bug. One older check changed its wording: a program whose file was not passed used to get the engine's `runtime error`; it is now refused earlier with a message that names the file.

Still open (CPU and memory limits were added afterwards, see below): a `tools/call` through a real client has not been shown (only the handshake and the tool list, with opencode 2.4.5), and the restriction relies on the text format of `voo plan`: if that format changes, the parser and this check must change with it (the test would fail if the format broke the pattern for the common cases, but not necessarily for every odd path). Do not expose the server to untrusted callers.

### Resource limits (2027-01-01)

Each child process the server starts (`voo plan` and `voo check` or `voo run`) now gets `setrlimit` limits: CPU seconds (default 60, `VOO_MCP_CPU_SECONDS`) and address space (default 2048 MB, `VOO_MCP_MEMORY_MB`), and core dumps are disabled. A program that dies from a limit gets an error result that names the limits, and the server keeps serving (checked by a ping after a stopped run). The 30 second wall-clock timeout stays. CPU time counts all threads of the engine (up to 16), so 60 s of CPU can be a few seconds of wall time. Unix only (it uses the `resource` module and `preexec_fn`); tested on Linux only, not on macOS or Windows.

How the defaults were chosen: a near-worst-case input (7.9 MB, above the server's 5 MB cap; 400,000 rows with high-cardinality string keys, group-by, sort) took 0.24 s of CPU, 0.22 s of wall time and 78 MB of memory, so the defaults are more than 200 times that. I could not construct a small program that runs away through `voo_run`, so the tests do not try; they set a tiny limit (1 MB) through the environment variable and check that a normal program is stopped with a message naming the limit. That proves the limit is applied to the child, not that the defaults stop every possible runaway.

A second fail-open, found while writing this: if `voo plan` itself died (killed by a limit or crashed), its output was empty, so the `write` and `Scan` checks saw nothing and passed the program through. Now a plan that fails is refused (with its diagnostics, host paths removed) and a plan killed by a limit is reported as such. Seeded bugs: ignoring plan failures fails 1 check (the unplannable program), and removing the limits from the children fails 1 check (the 1 MB limit). The branch for a plan killed by a limit is not separately distinguished by any test, because with a shared limit the run step dies too and the message is the same; its protection rests on reading the code. The test now has 42 checks.

Still open: a `tools/call` through a real client has not been shown (only the handshake and the tool list, with opencode 2.4.5), the protocol details are from memory, and the read restriction depends on the text format of `voo plan`. These limits make a casual runaway unlikely; they are not a sandbox, so do not expose the server to hostile callers.

### Tried with a real client: opencode 2.4.5 (2027-01-01)

Method: `opencode mcp add --env VOO_BIN=... voo -- python3 -I front/agent/mcp_server.py` in an empty scratch directory (project scope; the global configuration file was not touched, checked by its modification time and size before and after). It wrote `{"mcp": {"servers": {"voo": {"type": "local", "command": [...], "environment": {...}}}}}` to `opencode.json`. Seen in opencode's own log, once for each of three scratch directories: `mcp connected server=voo tools=3`. So a real client started the server, completed the handshake and received the three tool definitions.

What was not shown: a `tools/call` through the client. I then asked the model (opencode's default small model) to use `voo_check` on a program with a single `=`. It answered `E0100`, but its steps show it searched the directory for the tool name, read `opencode.json` as a plain file, and ran the `voo` binary in a shell; the reply therefore does not demonstrate the MCP tool being called, and the log has no record of a call to a `voo_*` tool. The model also wrote a scratch file outside the directory (`/tmp/test_voo_program.voi`), which I removed, and it left my server processes running until I killed them by PID.

Other observations: `opencode mcp list` printed "No MCP servers configured" in every case, including for an MCP server that the global configuration does define, so it is not a usable check in this version; `opencode debug config` does show the merged global and project configuration. Limits: one client, one version, one small model; the protocol details are from my memory and were not checked against the specification, but the fact that this client accepted the handshake and listed three tools is some evidence they are compatible.

### A second opencode attempt, with the Plan agent (2027-01-01)

Goal: force a real `tools/call` through the client. I ran `opencode run --agent plan` in an empty scratch directory with the server added by `opencode mcp add` (project scope). The log again shows `mcp connected server=voo tools=3` for that directory. The model still did not call `voo_check`: it searched for the tool name, read `opencode.json` as a file, tried a skill called `voo`, and ran the `voo` binary through a shell-like `execute` tool and a shell command, so its `E0100` came from the binary, not from the server. It also searched `/` and read files in `/tmp/voo-verify`, and wrote `/tmp/test_voo_program.voo` although the Plan agent is meant to be read-only; I removed that file. I could not get this model to call an MCP tool by prompting, and I stopped trying. What this shows about the server is nothing new (the handshake and tool list were accepted); what it shows about agent tooling is that an agent with file and shell access will use them, so run it in a throwaway directory.

As a last check I sent the server a handshake carrying the fields a spec-following client sends (`protocolVersion`, `capabilities`, `clientInfo`) with my own small script: `initialize` returned `capabilities`, `protocolVersion` and `serverInfo`; `tools/list` returned `name`, `description` and `inputSchema` for each tool; `tools/call` returned `content` and `isError` with the `E0100` diagnostic. That is my own client, so it shows the server is self-consistent, not that a third-party client can call a tool. No MCP client library is installed here and I did not install one. Still unshown: a `tools/call` made by a third-party client.

### A real tools/call through the official MCP client (2027-01-01)

What the two opencode attempts could not show, the official Python client did. In a separate virtual environment under `/tmp/voo-verify` (none of the existing environments was changed; the bench environment still has no `mcp`), I installed the official `mcp` package (2.4.1) and ran `front/tests/mcp_real_client.py`, which starts the server with the library's stdio client and calls it: initialize, ping, list the three tools (including the `files` argument of `voo_run`), `voo_check` (E0100 with its `MaybeIncorrect` fix), `voo_fix` (inserts the missing semicolon), `voo_run` on an attached file, a `write` program (refused, and no file written), a read outside `files` (refused) and an unknown tool (the client raises `MCPError`). 10 of 10 checks pass, and no server process is left behind. The client reported protocol version `2024-11-05`, the string my server sends, and accepted it; I have still not compared that string with the specification text.

The test needs a package that is not a dependency of this project, so it skips with exit code 0 when `mcp` cannot be imported (checked in the normal environment) and is part of the fresh-export script, where it skips unless the library is present. Seeded bugs: changing the server name in `initialize` fails 1 check; removing the `content` field from tool results makes the official client raise a pydantic `ValidationError` for `CallToolResult` (the test then fails by crashing, with no `FAIL` line), which is a third-party validator rejecting a malformed result. Limits: one client library, one version (2.4.1), one run of a script I wrote, so it covers only what the script exercises; the server is still not a sandbox and should not be exposed to hostile callers.
