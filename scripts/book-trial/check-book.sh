#!/usr/bin/env bash
# The book trial's mechanical rules 1 to 6 (rules.md): reads <leg folder>/book/*.md against the workbench
# sources beside it and prints PASS/FAIL/NOTE lines and `RESULT: n/m rules passed`. Writes check.txt in the
# run folder <leg>.run/ when that folder is writable (a leg running it itself cannot, and it does not matter).
# Rule 6 (chapters and a contents list) applies once the book has a chapter page or the leg holds `.book-full`.
# Usage: check-book.sh <leg folder>     Needs `node` and `wb` on PATH (a leg's bin/wb is the fallback); no repo.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
leg="$(cd "${1:?usage: check-book.sh <leg folder>}" && pwd)"
if ! command -v wb >/dev/null 2>&1; then
  [ -x "$leg/bin/wb" ] || { echo "no wb on PATH and no $leg/bin/wb"; exit 2; }
  export WB_CMD="$leg/bin/wb"
fi
out="$(node "$here/book-check.mjs" "$leg" 2>&1)"
code=$?
printf '%s\n' "$out"
log="$leg.run/check.txt"
if mkdir -p "$leg.run" 2>/dev/null && { printf '%s\n' "$out" > "$log"; } 2>/dev/null; then :; fi
exit "$code"
