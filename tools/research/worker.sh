#!/usr/bin/env bash
set -u
P="$(cd "$(dirname "$0")/../.." && pwd)"
slug="$1"; title="$2"; focus="$3"
out="$P/docs/research/$slug.md"
log="$P/docs/research/logs/$slug.log"
[ -s "$out" ] && { echo "skip $slug (exists)"; exit 0; }
read -r -d '' PROMPT <<PEOF
You are a research worker for the Voo programming language project. Read $P/docs/BRIEF.md first.
Today is 2026-12-30. Use WebSearch and WebFetch to get current information; do not rely on memory for numbers, versions or dates.
Topic: $title
Focus: $focus
Write exactly one file: $out (Markdown, 600-1000 words) with these sections:
1. Key findings (what is the state of the art)
2. Numbers (benchmarks, sizes, speeds; each with source and date; mark anything you could not verify as UNVERIFIED)
3. Implications for Voo (concrete design decisions this suggests)
4. Recommendation (one decisive choice, plus the main tradeoff)
5. Open questions
6. Sources (URLs actually fetched)
Rules: be evidence-based, no invented citations or figures, no hype. Do not create or edit any other file. When finished, reply with one line: DONE $slug.
PEOF
for attempt in 1 2 3 4 5 6; do
  claude -p "$PROMPT" ${MODEL:+--model "$MODEL"} --permission-mode dontAsk --allowedTools "WebSearch WebFetch Read Write" > "$log" 2>&1
  [ -s "$out" ] && { echo "ok   $slug (attempt $attempt)"; exit 0; }
  if grep -q "429\|THROTTLING" "$log"; then sleep 300; else sleep 30; fi
done
echo "FAIL $slug (see logs/$slug.log)"
