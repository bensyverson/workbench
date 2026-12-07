#!/usr/bin/env bash
# The GPU dogfood's check. A leg writes one file, <task>.bench: a language of per-pixel pictures (`gpu` functions and a
# `surface` node), in the stage 3 and 4 kits' shape:
#   1. the kit's files (kit-check.bench, packages/) are unchanged;
#   2. every other .bench file at the top of the leg's folder checks clean (so the packages load);
#   3. gpu-check.mjs runs `wb bench check <task>.bench` (the checker, which holds the `gpu` subset: R001 to R008) and
#      `wb gpu <task>.bench --grid <n> --pixels` (the shader and the interpreter's pixels), and sorts each finding into
#      KNOWN GAP (not built yet, per MODULES.md "What does not check yet": `f32 in` does not parse, a trapping
#      operation is refused R007 unproven, a record or list is refused R002) or REAL, which fails the run;
#   4. the file holds what the task asks, read from its text.
# A picture that draws one flat color fails too. Nothing here puts pixels on a screen: the leg's report is the data.
# Exit 0 when nothing in 1 to 4 is wrong, 1 on any finding, 2 on usage.
# Usage: check.sh <leg folder> [<grid>]      (the folder's name starts with the task: texture-, lens- or plot-; grid 24)
# Uses $WB if set, else target/release/wb, else target/debug/wb, else builds release.
set -u
leg="${1:?usage: check.sh <leg folder> [<grid>]}"
leg="$(cd "$leg" && pwd)" || { echo "no folder $1"; exit 2; }
grid="${2:-24}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
case "$(basename "$leg")" in
  texture-*) task=texture ;;
  lens-*) task=lens ;;
  plot-*) task=plot ;;
  *) echo "the folder's name must start with texture-, lens- or plot-"; exit 2 ;;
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
node "$here/gpu-check.mjs" "$wb" "$task" "$leg" "$grid" || status=1

if [ $status -eq 0 ]; then echo "== all passed (the file checks, the shader lowers and draws more than one color on the grid; known gaps are listed above; the picture on a screen and the report are the data)"; fi
exit $status
