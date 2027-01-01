// Usage: node test.mjs <native voo binary>   (compares the packaged component with the native disk run)
import { execFileSync } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { check, runFiles } from "./index.mjs";
const native = process.argv[2];
if (!native) { console.error("usage: node test.mjs <native voo binary>"); process.exit(2); }
const A = 'id,s,n\n1,a,5\n2,b,\n3,"x,y",7\n4,"two\nlines",-2\n5,é日,9\n';
const DECL = 'table a(id: u64, s: str, n: i64) from "a.csv";\n';
const QS = ["a |> select(id, s, n);", "a |> group(s) |> agg(c: count(), sn: sum(n)) |> sort(s);", "a |> sort(s, desc(n)) |> select(id);", "a |> filter(n > 0) |> select(id, n);"];
let bad = 0;
const t = (ok, label) => { console.log(ok ? "PASS" : "FAIL", label); if (!ok) bad++; };
const d = mkdtempSync(tmpdir() + "/voo-web-");
writeFileSync(d + "/a.csv", A);
for (const q of QS) {
  writeFileSync(d + "/q.voo", DECL + q + "\n");
  const want = execFileSync(native, ["run", d + "/q.voo"], { cwd: d }).toString();
  const r = runFiles(DECL + q + "\n", { "a.csv": A });
  t(r.ok && r.csv === want, "runFiles equals the native disk run: " + q);
}
const miss = runFiles(DECL + "a |> select(id);\n", {});
t(!miss.ok && miss.error.includes("not among the provided files"), "a file that is not provided is an error");
const w = runFiles(DECL + 'a |> select(id) |> write("o.csv");\n', { "a.csv": A });
t(!w.ok, "write is refused");
const diag = runFiles(DECL + "a |> select(nope);\n", { "a.csv": A });
t(!diag.ok && diag.error.includes("nope"), "a diagnostic comes back as an error string");
t(Array.isArray(check(DECL + QS[0] + "\n")) && check(DECL + QS[0] + "\n").length === 0, "check() returns [] for a valid program");
t(check(DECL + "a |> select(nope);\n").length === 1, "check() returns one diagnostic for an unknown column");
console.log("TOTAL FAILURES", bad);
process.exit(bad ? 1 : 0);
