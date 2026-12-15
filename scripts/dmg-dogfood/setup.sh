#!/usr/bin/env bash
# Makes a leg's folder for the dmg dogfood: legs/<task>-<model>/, empty. The leg writes its own Program
# (<task>.bench) and script (<task>.wbrun) there; the draft package is packages/dmg/ above it.
# Usage: setup.sh <mole | snake | board> <model>      Refuses a folder that already exists.
set -eu
usage="usage: setup.sh <mole | snake | board> <model>"
task="${1:?$usage}"
model="${2:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
case "$task" in mole | snake | board) ;; *) echo "unknown task $task: mole, snake or board"; exit 2 ;; esac
leg="$here/legs/$task-$model"
if [ -e "$leg" ]; then echo "$leg exists already: a leg starts from an empty folder"; exit 2; fi
mkdir -p "$leg"
echo "$leg"
