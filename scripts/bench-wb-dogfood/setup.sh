#!/usr/bin/env bash
# Makes a leg's folder for the stage 4 dogfood: legs/<task>-<model>/ holding a copy of the task's kit
# (its fixture packages and `kit-check.bench`) and the kit's own `workbench` and `units` packages,
# with .kit.sha256 so check.sh can tell the kit was left unchanged.
# Usage: setup.sh <camera | survey | typeset> <model>      Refuses a folder that already exists.
set -eu
usage="usage: setup.sh <camera | survey | typeset> <model>"
task="${1:?$usage}"
model="${2:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
case "$task" in camera | survey | typeset) ;; *) echo "unknown task $task: camera, survey or typeset"; exit 2 ;; esac
leg="$here/legs/$task-$model"
if [ -e "$leg" ]; then echo "$leg exists already: a leg starts from an empty folder"; exit 2; fi
mkdir -p "$leg/packages"
cp -R "$here/kits/$task/." "$leg/"
# `use "workbench"` and `use "units"` are found as folders until built-in resolution lands
# (WORKBENCH.md, "What does not check yet"), so each leg gets a copy of the kit's own.
cp -R "$root/kit/bench/packages/workbench" "$leg/packages/workbench"
cp -R "$root/kit/bench/packages/units" "$leg/packages/units"
(cd "$leg" && find . -type f ! -name .kit.sha256 | LC_ALL=C sort | xargs shasum -a 256 > .kit.sha256)
echo "$leg"
