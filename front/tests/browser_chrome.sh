#!/usr/bin/env bash
# Calls the jco-transpiled component from headless Chrome and compares with the native binary.
# Usage: browser_chrome.sh <component.wasm> <native voo binary>   (needs node, npm, google-chrome, python3; installs jco from npm into a scratch dir)
set -u
C=$(realpath "$1"); NAT=$(realpath "$2")
N=$(mktemp -d "$HOME/.cache/voo-web-XXXXXX"); cd "$N" || exit 1
trap 'kill $SP 2>/dev/null; cd /; rm -rf "$N"' EXIT
npm init -y >/dev/null 2>&1; npm pkg set type=module >/dev/null 2>&1
npm install --no-audit --no-fund @bytecodealliance/jco @bytecodealliance/preview2-shim >/dev/null 2>&1
cp "$C" voo.wasm
npx --no-install jco transpile voo.wasm -o out --name voo >/dev/null 2>&1
printf 'id,s,n\n1,a,5\n2,b,\n3,"x,y",7\n4,"two\nlines",-2\n5,é日,9\n' > a.csv
printf 'table a(id: u64, s: str, n: i64) from "a.csv";\na |> group(s) |> agg(c: count(), sn: sum(n)) |> sort(s);\n' > q.voo
"$NAT" run q.voo > expected.txt
node - <<'JSEOF'
const fs = require("fs");
const SH = "node_modules/@bytecodealliance/preview2-shim";
const src = fs.readFileSync("out/voo.js", "utf8");
const specs = [...new Set([...src.matchAll(/from "(@bytecodealliance\/preview2-shim\/[^"]+)"/g)].map(m => m[1]))];
const imports = {};
for (const s of specs) { const f = `${SH}/dist/browser/${s.split("/").pop()}.js`; if (fs.existsSync(f)) imports[s] = "/" + f; }
const A = fs.readFileSync("a.csv", "utf8"), expected = fs.readFileSync("expected.txt", "utf8"), q = fs.readFileSync("q.voo", "utf8");
fs.writeFileSync("index.html", `<!doctype html><meta charset="utf-8"><body><pre id="r">running</pre>
<script type="importmap">${JSON.stringify({ imports })}</script>
<script type="module">
const out = document.getElementById("r");
try {
  const m = await import("/out/voo.js");
  const A = ${JSON.stringify(A)}, expected = ${JSON.stringify(expected)}, src = ${JSON.stringify(q)};
  const r = m.query.runFiles(src, [{ path: "a.csv", text: A }]);
  let missing = "no error"; try { m.query.runFiles(src, []); } catch (e) { missing = String(e.payload ?? e.message); }
  out.textContent = ["BROWSERDONE", "equals_native=" + (r === expected), "missing_file_error=" + missing.includes("not among the provided files")].join(" ");
} catch (e) { out.textContent = "BROWSERFAILED " + String(e && (e.stack || e.message || e)).split("\\n").slice(0, 3).join(" | "); }
</script>`);
console.log("import map entries:", Object.keys(imports).length, "of", specs.length);
JSEOF
python3 -m http.server 8765 --bind 127.0.0.1 > server.log 2>&1 &
SP=$!
sleep 2
R=$(timeout 90 google-chrome --headless=new --no-sandbox --disable-gpu --virtual-time-budget=30000 --dump-dom http://127.0.0.1:8765/index.html 2>/dev/null | grep -o '<pre id="r">[^<]*' | head -1)
echo "$R"
case "$R" in *"BROWSERDONE equals_native=true missing_file_error=true"*) exit 0;; *) exit 1;; esac
