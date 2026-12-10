#!/usr/bin/env bash
# The host draft's check, for Programs written against the draft `host` package (HOST.md):
#   1. the draft's own rules, HD01 to HD10 (HOST.md, "The rules"), which today's checker cannot see;
#   2. `wb bench check` over a copy of the Program's folder in today's Bench: the draft's new forms
#      (`use host`, `persist`, `i64`, `u64`, the `Bytes` accessors, `file <c>: Bytes`, `.file`,
#      `pick`, `drop`, `image`) become stand-ins, so every other rule of the language is checked.
#      Findings point at the Program's own lines; one the draft lifts is shown as `accepted`.
# It prints the capabilities each Program uses, as `wb check` will ([host.by-use]).
# Exit 0 when nothing is wrong, 1 on any finding, 2 on usage.
# Usage: check.sh <program.bench>...
# Uses $WB if set, else target/release/wb or target/debug/wb of this checkout or of the main one.
set -u
if [ $# -eq 0 ]; then echo "usage: check.sh <program.bench>..."; exit 2; fi
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
wb="${WB:-}"
if [ -z "$wb" ]; then
  main="$(git -C "$root" worktree list --porcelain 2>/dev/null | sed -n '1s/^worktree //p')"
  for c in "$root/target/release/wb" "$root/target/debug/wb" "$main/target/release/wb" "$main/target/debug/wb"; do
    if [ -x "$c" ]; then wb="$c"; break; fi
  done
fi
if [ -z "$wb" ]; then echo "no wb found: build it (cargo build -p wb-cli --release) or set \$WB"; exit 2; fi
exec node "$here/host-check.mjs" "$wb" "$@"
