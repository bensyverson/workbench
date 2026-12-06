#!/usr/bin/env bash
# Makes a leg's folder for the stage 3 view dogfood: legs/<task>-<model>/ holding a copy of the task's kit
# (its fixture packages and `kit-check.bench`), with .kit.sha256 so check.sh can tell the kit was left
# unchanged. The kit's `view` package is built in (`use "view"`), so a leg's folder holds no copy of it.
# Usage: setup.sh <lens | peg> <model>      Refuses a folder that already exists.
set -eu
usage="usage: setup.sh <lens | peg> <model>"
task="${1:?$usage}"
model="${2:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
case "$task" in lens | peg) ;; *) echo "unknown task $task: lens or peg"; exit 2 ;; esac
leg="$here/legs/$task-$model"
if [ -e "$leg" ]; then echo "$leg exists already: a leg starts from an empty folder"; exit 2; fi
mkdir -p "$leg"
cp -R "$here/kits/$task/." "$leg/"
(cd "$leg" && find . -type f ! -name .kit.sha256 | LC_ALL=C sort | xargs shasum -a 256 > .kit.sha256)
echo "$leg"
