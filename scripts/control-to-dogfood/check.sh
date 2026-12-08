#!/usr/bin/env bash
# The control-to dogfood's check. A leg writes one file, <task>.bench: a Program (a design or a patch) and the `ui`
# block of the Controls that write it, with `to:`:
#   1. the kit's files (fixture package, kit-check.bench) are unchanged;
#   2. every other .bench file at the top of the leg's folder checks clean;
#   3. the leg's file <task>.bench exists and `wb bench check` is clean (a finding is printed with its tip);
#   4. run-controls.mjs plays every Control of the page's generated form (the wb-core example `play_controls`: the
#      page's own Live), reads from the committed text where each write landed and in what form (f64 literal for an
#      f64 target, int for an int one, an enum member, a bool, a text, a vec2's component), checks the choice shows
#      its `label:` text, and calls each view on two states to read the `send`s: a click that plays a Control with a
#      value computed from state sends the right value, at the Control whose `to:` is the place the task names.
# Exit 0 when nothing in 1 to 4 is wrong, 1 on any finding, 2 on usage.
# Usage: check.sh <leg folder>      (the folder's name starts with the task: lens- or synth-)
# Uses $WB (default target/release/wb) and $PLAY (default target/debug/examples/play_controls, built with
# `cargo build -p wb-core --example play_controls` when missing).
set -u
leg="${1:?usage: check.sh <leg folder>}"
leg="$(cd "$leg" && pwd)" || { echo "no folder $1"; exit 2; }
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
wb="${WB:-$root/target/release/wb}"
play="${PLAY:-$root/target/debug/examples/play_controls}"
case "$(basename "$leg")" in
  lens-*) task=lens ;;
  synth-*) task=synth ;;
  *) echo "the folder's name must start with lens- or synth-"; exit 2 ;;
esac
file="$task.bench"
if [ ! -x "$wb" ]; then
  echo "building wb (cargo build -p wb-cli --release) ..."
  (cd "$root" && cargo build -p wb-cli --release -q) || { echo "the build of wb failed"; exit 2; }
fi
if [ ! -x "$play" ]; then
  echo "building play_controls (cargo build -p wb-core --example play_controls) ..."
  (cd "$root" && cargo build -p wb-core --example play_controls -q) || { echo "the build of play_controls failed"; exit 2; }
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
  echo "== the Controls are played"
  node "$here/run-controls.mjs" "$wb" "$play" "$leg" "$task" || status=1
else
  echo "   FINDING: $file does not check (the findings above, each with its tip): its Controls were not played"
  status=1
fi

if [ $status -eq 0 ]; then echo "== all passed (every write landed at the named place in the target's own type; your report is the data on the rest)"; fi
exit $status
