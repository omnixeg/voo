#!/usr/bin/env bash
u="$1"
ua="Mozilla/5.0"
c=$(curl -sS -o /dev/null -L -m 12 --max-redirs 5 -A "$ua" -I -w "%{http_code}" "$u" 2>/dev/null)
case "$c" in 2*|3*) ;; *) c=$(curl -sS -o /dev/null -L -m 12 --max-redirs 5 -A "$ua" -r 0-0 -w "%{http_code}" "$u" 2>/dev/null);; esac
printf "%s\t%s\n" "${c:-000}" "$u"
