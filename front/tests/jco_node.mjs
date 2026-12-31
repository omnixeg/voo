// Calls the jco-transpiled component from Node. Usage: node jco_node.mjs <path to out/voo.js> <path to native voo binary>
import { execFileSync } from "node:child_process";
import { writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
const [entry, native] = process.argv.slice(2);
const m = await import(entry);
const q = m.query ?? m["voo:engine/query"] ?? m;
const A = 'id,s,n\n1,a,5\n2,b,\n3,"x,y",7\n4,"two\nlines",-2\n5,é日,9\n';
const DECL = 'table a(id: u64, s: str, n: i64) from "a.csv";\n';
const src = DECL + "a |> group(s) |> agg(c: count(), sn: sum(n)) |> sort(s);\n";
console.log("exports:", Object.keys(q).join(", "));
let ok = true;
const r = q.runFiles(src, [{ path: "a.csv", text: A }]);
const d = mkdtempSync(tmpdir() + "/voo-js-");
writeFileSync(d + "/a.csv", A); writeFileSync(d + "/q.voo", src);
const want = execFileSync(native, ["run", d + "/q.voo"], { cwd: d }).toString();
console.log("equals native disk run:", r === want); ok &&= r === want;
let err = null; try { q.runFiles(src, []); } catch (e) { err = e; }
const msg = err ? (err.payload ?? err.message ?? String(err)) : "";
console.log("missing file is an error:", !!err && String(msg).includes("not among the provided files")); ok &&= !!err;
let diag = null; try { q.runFiles(DECL + "a |> select(nope);\n", [{ path: "a.csv", text: A }]); } catch (e) { diag = e; }
console.log("diagnostic is an error:", !!diag); ok &&= !!diag;
console.log("check() on valid program returns", JSON.stringify(q.check(src)));
console.log(ok ? "JS CALL OK" : "JS CALL FAILED");
process.exit(ok ? 0 : 1);
