#!/usr/bin/env bash
# Makes a leg's folder for the stage 2 dogfood: legs/<task>-<model>/ holding a copy of the task's kit
# (library code, packages and data), with .kit.sha256 so check.sh can tell the kit was left unchanged.
# Usage: setup.sh <langplay | data> <model>      Refuses a folder that already exists.
set -eu
task="${1:?usage: setup.sh <langplay | data> <model>}"
model="${2:?usage: setup.sh <langplay | data> <model>}"
here="$(cd "$(dirname "$0")" && pwd)"
case "$task" in langplay | data) ;; *) echo "unknown task $task: langplay or data"; exit 2 ;; esac
leg="$here/legs/$task-$model"
if [ -e "$leg" ]; then echo "$leg exists already: a leg starts from an empty folder"; exit 2; fi
mkdir -p "$leg"
cp -R "$here/kits/$task/." "$leg/"
(cd "$leg" && find . -type f ! -name .kit.sha256 | LC_ALL=C sort | xargs shasum -a 256 > .kit.sha256)
echo "$leg"
