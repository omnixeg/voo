#!/usr/bin/env bash
P="$(cd "$(dirname "$0")/../.." && pwd)"
n="$1"; src=$(ls $P/docs/research/$n-*.md | head -1); out="$P/docs/verify/claims/$n.md"; log="$P/docs/verify/claims/$n.log"
[ -s "$out" ] && { echo "skip $n"; exit 0; }
PROMPT="You are an independent fact-checker. Read $src. Pick the 5 most load-bearing factual or numeric claims in section 2 (Numbers) that are NOT marked UNVERIFIED and that cite a source URL. For each, WebFetch that source and decide: CONFIRMED, CONTRADICTED, or NOT FOUND (source fetched but does not state it, or fetch failed). Write exactly one file $out, max 300 words, as a table: claim | source URL | verdict | a quote of at most 15 words from the source or the reason. End with one line: SUMMARY c=<confirmed> x=<contradicted> n=<not found>. Do not edit any other file. Reply: DONE $n."
for a in 1 2 3; do
  claude -p "$PROMPT" --permission-mode dontAsk --allowedTools "WebFetch Read Write" > "$log" 2>&1 < /dev/null
  [ -s "$out" ] && { echo "ok   $n (attempt $a)"; exit 0; }
  grep -q "429\|priority_access" "$log" && sleep 300 || sleep 20
done
echo "FAIL $n"
