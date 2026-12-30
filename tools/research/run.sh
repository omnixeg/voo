#!/usr/bin/env bash
P=/home/osiris/voo-programming-language
JOBS="${JOBS:-6}"
cd "$P" || exit 1
grep -v '^\s*$' tools/research/topics.txt | \
  xargs -P "$JOBS" -I{} bash -c 'IFS="|" read -r s t f <<< "$1"; tools/research/worker.sh "$s" "$t" "$f"' _ {}
echo "ALL WORKERS FINISHED"
