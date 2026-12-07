#!/usr/bin/env bash
# The page dogfood's check. A leg writes one file, <task>.bench, using the drafts of actions and audio out:
#   1. the kit's files (fixture packages, kit-check.bench) are unchanged;
#   2. every other .bench file at the top of the leg's folder checks clean (so the fixtures load);
#   3. `wb bench check <task>.bench --json`, whose findings classify.mjs sorts into EXPECTED (the drafts' unbuilt
#      entry and names: the `action` entry, `Gives`, `Step`, `edit`, `Mono`, `Stereo`, `.audio`), PROBABLE FALLOUT (a
#      line that uses one of them) and REAL; a REAL finding fails;
#   4. the file holds what the task asks, read from its text (classify.mjs).
# Nothing here runs an action or a step: the drafts do not parse, and the checker drops an `action` entry whole, so
# an action's body is not checked. The leg's report is the data.
# Exit 0 when nothing in 1 to 4 is wrong, 1 on any finding, 2 on usage.
# Usage: check.sh <leg folder>      (the folder's name starts with the task: lens-, peg- or fm-)
# Uses $WB if set, else target/release/wb, else target/debug/wb, else builds release.
set -u
leg="${1:?usage: check.sh <leg folder>}"
leg="$(cd "$leg" && pwd)" || { echo "no folder $1"; exit 2; }
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
case "$(basename "$leg")" in
  lens-*) task=lens ;;
  peg-*) task=peg ;;
  fm-*) task=fm ;;
  *) echo "the folder's name must start with lens-, peg- or fm-"; exit 2 ;;
esac
file="$task.bench"
wb="${WB:-}"
if [ -z "$wb" ]; then
  if [ -x "$root/target/release/wb" ]; then wb="$root/target/release/wb"
  elif [ -x "$root/target/debug/wb" ]; then wb="$root/target/debug/wb"
  else
    echo "building wb (cargo build -p wb-cli --release) ..."
    (cd "$root" && cargo build -p wb-cli --release -q) || { echo "the build of wb failed"; exit 2; }
    wb="$root/target/release/wb"
  fi
fi
status=0

echo "== the kit's files are unchanged"
if [ -f "$leg/.kit.sha256" ]; then
  if ! (cd "$leg" && shasum -a 256 -c --quiet .kit.sha256 >/dev/null 2>&1); then
    echo "   FINDING: the kit's files were changed (only your own files may change):"
    (cd "$leg" && shasum -a 256 -c --quiet .kit.sha256 2>&1 | sed 's/^/   /')
    status=1
  fi
else
  echo "   FINDING: no .kit.sha256 in the folder: it was not made by setup.sh"
  status=1
fi

shopt -s nullglob
for f in "$leg"/*.bench; do
  b="$(basename "$f")"
  if [ "$b" = "$file" ]; then continue; fi
  case "$b" in scratch-*) continue ;; esac
  echo "== wb bench check $b"
  (cd "$leg" && "$wb" bench check "$b") || status=1
done

echo "== the file $file"
if [ ! -f "$leg/$file" ]; then
  echo "   FINDING: $leg/$file is missing: the task's file must be named $file"
  exit 1
fi
json="$(mktemp "${TMPDIR:-/tmp}/page-dogfood-XXXXXX")"
(cd "$leg" && "$wb" bench check "$file" --json > "$json" 2>&1)
if ! node -e 'JSON.parse(require("fs").readFileSync(process.argv[1], "utf8"))' "$json" 2>/dev/null; then
  echo "   FINDING: the checker printed no JSON for $file:"
  sed 's/^/   /' "$json"
  rm -f "$json"
  exit 1
fi
node "$here/classify.mjs" "$task" "$leg" "$json" || status=1
rm -f "$json"

if [ $status -eq 0 ]; then echo "== all passed (no REAL finding and the task's shapes are there; the drafts do not parse, so nothing ran: your report is the data)"; fi
exit $status
