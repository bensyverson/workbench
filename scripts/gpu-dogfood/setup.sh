#!/usr/bin/env bash
# Makes a leg's folder for the GPU dogfood: legs/<task>-<model>/ holding a copy of the task's kit
# (kit-check.bench and packages/), with .kit.sha256 so check.sh can tell the kit was left unchanged, and writes
# the leg's brief, LEG-PROMPT.md's fenced block filled in, to legs/<task>-<model>.prompt.md (beside the folder).
# packages/shade is copied from kit/bench/packages/shade (one copy of the kit's own package: it is on disk, not
# built in) and, for `lens`, packages/lensbench from ../bench-view-dogfood/kits/lens/ (the stage 3 fixture).
# It also builds the wb it checks with, once, if neither target/release/wb nor target/debug/wb exists.
# Usage: setup.sh <texture | lens | plot> <model>      Refuses a folder that already exists.
set -eu
usage="usage: setup.sh <texture | lens | plot> <model>"
task="${1:?$usage}"
model="${2:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
case "$task" in texture | lens | plot) ;; *) echo "unknown task $task: texture, lens or plot"; exit 2 ;; esac
leg="$here/legs/$task-$model"
if [ -e "$leg" ]; then echo "$leg exists already: a leg starts from an empty folder"; exit 2; fi
if [ -z "${WB:-}" ] && [ ! -x "$root/target/release/wb" ] && [ ! -x "$root/target/debug/wb" ]; then
  echo "building wb once (cargo build -p wb-cli --release) ..." >&2
  (cd "$root" && cargo build -p wb-cli --release -q) || { echo "the build of wb failed" >&2; exit 2; }
fi
mkdir -p "$leg/packages"
cp -R "$here/kits/$task/." "$leg/"
cp -R "$root/kit/bench/packages/shade" "$leg/packages/shade"
if [ "$task" = lens ]; then cp -R "$here/../bench-view-dogfood/kits/lens/packages/lensbench" "$leg/packages/lensbench"; fi
(cd "$leg" && find . -type f ! -name .kit.sha256 | LC_ALL=C sort | xargs shasum -a 256 > .kit.sha256)
# The brief: the one fenced block of LEG-PROMPT.md, with <leg>, <task> and <file> filled.
awk '/^```/ { n++; next } n == 1 { print }' "$here/LEG-PROMPT.md" \
  | sed -e "s/<leg>/$task-$model/g" -e "s/<task>/$task/g" -e "s/<file>/$task.bench/g" > "$leg.prompt.md"
echo "$leg"
