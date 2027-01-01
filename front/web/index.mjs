// Thin wrapper over the jco-transpiled component `voo:engine/query`.
// files: an object mapping the path exactly as written in `from "..."` to the file text.
import { query } from "./dist/voo.js";

export function check(source) {
  return query.check(source);
}

// Returns { ok: true, csv } or { ok: false, error }. Never touches a file system: a file that is not listed is an error,
// and `write` and Parquet input are refused.
export function runFiles(source, files) {
  const list = Object.entries(files).map(([path, text]) => ({ path, text }));
  try {
    return { ok: true, csv: query.runFiles(source, list) };
  } catch (e) {
    return { ok: false, error: String((e && (e.payload ?? e.message)) ?? e) };
  }
}
