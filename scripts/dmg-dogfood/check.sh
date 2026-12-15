#!/usr/bin/env bash
# The dmg dogfood's check: `wb bench check --deny-warnings` on the leg's <task>.bench, then the task's
# acceptance script (tasks/<task>.wbrun) and the leg's own script (<task>.wbrun beside the Program, at
# least 3 `expect` lines) under `wb run`. Scratch files are not checked. Prints "all passed" on exit 0;
# exit 1 on any finding or failed command, 2 on usage.
# Usage: check.sh <leg folder>      (the folder's name starts with the task: mole-, snake- or board-)
# Uses $WB, else target/release/wb of this checkout, else the main checkout's.
set -u
leg="${1:?usage: check.sh <leg folder>}"
leg="$(cd "$leg" && pwd)" || { echo "no folder $1"; exit 2; }
here="$(cd "$(dirname "$0")" && pwd)"
case "$(basename "$leg")" in
  mole-*) task=mole ;;
  snake-*) task=snake ;;
  board-*) task=board ;;
  *) echo "the folder's name must start with mole-, snake- or board-"; exit 2 ;;
esac
wb="${WB:-$here/../../target/release/wb}"
if [ ! -x "$wb" ]; then
  main="$(git -C "$here" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)"
  wb="${main%/.git}/target/release/wb"
fi
[ -x "$wb" ] || { echo "no wb found: set WB=<path to wb>"; exit 2; }
program="$leg/$task.bench"
own="$leg/$task.wbrun"
[ -f "$program" ] || { echo "FINDING: $program is missing: the task's Program must be named $task.bench"; exit 1; }
cd "$leg" || exit 2

echo "== wb bench check"
"$wb" bench check --deny-warnings "$task.bench" || exit 1

# Only the commands that failed or said something are worth a leg's reading; the summary line always.
run() {
  local out status
  out="$("$wb" run "$task.bench" < "$1" 2>&1)"
  status=$?
  if [ $status -ne 0 ]; then
    printf '%s\n' "$out" | awk '/^> / { block = 1 } block { print }'
  else
    printf '%s\n' "$out" | tail -n 1
  fi
  return $status
}

echo "== wb run: the task's acceptance script (tasks/$task.wbrun)"
run "$here/tasks/$task.wbrun" || exit 1

[ -f "$own" ] || { echo "FINDING: $own is missing: your own wb run script must be named $task.wbrun"; exit 1; }
if [ "$(grep -cE '^[[:space:]]*(@[^ ]+ +)?expect ' "$own")" -lt 3 ]; then
  echo "FINDING: $task.wbrun needs at least 3 expect lines"
  exit 1
fi
echo "== wb run: your script ($task.wbrun)"
run "$own" || exit 1
echo "== all passed (your report is the data on the rest)"
