#!/usr/bin/env bash
# The stage 3 view dogfood's check. A leg writes one file, <task>.bench, of views, panels and Controls:
#   1. the kit's files (fixture packages, kit-check.bench) are unchanged;
#   2. every other .bench file at the top of the leg's folder checks clean (kit-check.bench among them, so the
#      fixtures load);
#   3. the leg's file <task>.bench exists and `wb bench check` is clean: a finding with an E code is a parse
#      error, K a package that did not load, the rest (A, B, S) the checker's, each printed with its tip;
#   4. every view (an entry `fn <name>(st, p, v: View) -> Node` of the file's `ui` block; a panel returns Box)
#      runs with `wb bench run <file> ui:<name>` on each of the fixture's states and returns nodes:
#      run-views.mjs prints a TALLY line per
#      view and state (nodes, tags, gestures found) and a FINDING for each thing the task asks that the nodes
#      do not show (a Grip per surface, a click per row or node, the error marked, a deeper tree for a deeper
#      source). A finding fails the run.
# What the checker holds now is in VIEWS.md: a target's type, a Control's record, every name and attribute.
# What it does not is the render check's (frame rules, props, a bound range): run-views.mjs prints those as
# findings until that leaf lands. A passing run does not say the views are right; the leg's REPORT is the data.
# Exit 0 when nothing in 1 to 4 is wrong, 1 on any finding, 2 on usage.
# Usage: check.sh <leg folder>      (the folder's name starts with the task: lens- or peg-)
# Uses $WB if set, else target/release/wb, built with `cargo build -p wb-cli --release` when missing.
set -u
leg="${1:?usage: check.sh <leg folder>}"
leg="$(cd "$leg" && pwd)" || { echo "no folder $1"; exit 2; }
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
wb="${WB:-$root/target/release/wb}"
case "$(basename "$leg")" in
  lens-*) task=lens ;;
  peg-*) task=peg ;;
  *) echo "the folder's name must start with lens- or peg-"; exit 2 ;;
esac
file="$task.bench"
if [ ! -x "$wb" ]; then
  echo "building wb (cargo build -p wb-cli --release) ..."
  (cd "$root" && cargo build -p wb-cli --release -q) || { echo "the build of wb failed"; exit 2; }
fi
rm -f "$leg/zz-drive.bench"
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
  echo "== wb bench check $b"
  (cd "$leg" && "$wb" bench check "$b") || status=1
done

echo "== the file $file"
if [ ! -f "$leg/$file" ]; then
  echo "   FINDING: $leg/$file is missing: the task's file must be named $file"
  exit 1
fi
if (cd "$leg" && "$wb" bench check "$file"); then
  echo "== the views run on the fixture's states"
  node "$here/run-views.mjs" "$wb" "$leg" "$task" || status=1
else
  echo "   FINDING: $file does not check (the findings above, each with its tip): its views were not run"
  status=1
fi

if [ $status -eq 0 ]; then echo "== all passed (the views check and run on the fixture's states; the render check and the paths are not built yet: your report is the data)"; fi
exit $status
