#!/usr/bin/env bash
# The host-draft dogfood's check: runs scripts/host-draft/check.sh (the draft's rules HD01 to HD10, then
# `wb bench check` over a copy in today's Bench) on the leg's <task>.bench. Scratch files are not checked.
# Exit 0 when nothing is wrong, 1 on any finding, 2 on usage. Prints "all passed" on exit 0.
# Usage: check.sh <leg folder>      (the folder's name starts with the task: csv-, habit-, photo- or chip8-)
# Uses $WB if set (see scripts/host-draft/check.sh).
set -u
leg="${1:?usage: check.sh <leg folder>}"
leg="$(cd "$leg" && pwd)" || { echo "no folder $1"; exit 2; }
here="$(cd "$(dirname "$0")" && pwd)"
case "$(basename "$leg")" in
  csv-*) task=csv ;;
  habit-*) task=habit ;;
  photo-*) task=photo ;;
  chip8-*) task=chip8 ;;
  *) echo "the folder's name must start with csv-, habit-, photo- or chip8-"; exit 2 ;;
esac
file="$leg/$task.bench"
if [ ! -f "$file" ]; then
  echo "FINDING: $file is missing: the task's file must be named $task.bench"
  exit 1
fi
"$here/../host-draft/check.sh" "$file"
status=$?
if [ $status -eq 0 ]; then echo "== all passed (well formed against the draft; your report is the data on the rest)"; fi
exit $status
