#!/usr/bin/env bash
# Makes a leg's folder for the page dogfood: legs/<task>-<model>/ holding a copy of the task's kit, with
# .kit.sha256 so check.sh can tell the kit was left unchanged, and writes the leg's brief, LEG-PROMPT.md's fenced
# block filled in, to legs/<task>-<model>.prompt.md (beside the folder, so the leg does not see it there).
# The `lens` and `peg` kits are the stage 3 view dogfood's fixture packages, copied from
# ../bench-view-dogfood/kits/<task>/ (one copy of each fixture; its rehash.sh refills the manifests); `fm` has
# no fixture, only kit-check.bench. The kit's `view` package is built in (`use "view"`).
# Usage: setup.sh <lens | peg | fm> <model>      Refuses a folder that already exists.
set -eu
usage="usage: setup.sh <lens | peg | fm> <model>"
task="${1:?$usage}"
model="${2:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
case "$task" in lens | peg | fm) ;; *) echo "unknown task $task: lens, peg or fm"; exit 2 ;; esac
leg="$here/legs/$task-$model"
if [ -e "$leg" ]; then echo "$leg exists already: a leg starts from an empty folder"; exit 2; fi
case "$task" in
  fm) kit="$here/kits/fm" ;;
  *) kit="$here/../bench-view-dogfood/kits/$task" ;;
esac
mkdir -p "$leg"
cp -R "$kit/." "$leg/"
(cd "$leg" && find . -type f ! -name .kit.sha256 | LC_ALL=C sort | xargs shasum -a 256 > .kit.sha256)
# The brief: the one fenced block of LEG-PROMPT.md, with <leg>, <task> and <file> filled.
awk '/^```/ { n++; next } n == 1 { print }' "$here/LEG-PROMPT.md" \
  | sed -e "s/<leg>/$task-$model/g" -e "s/<task>/$task/g" -e "s/<file>/$task.bench/g" > "$leg.prompt.md"
echo "$leg"
