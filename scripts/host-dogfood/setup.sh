#!/usr/bin/env bash
# Makes a leg's folder for the host-draft dogfood: legs/<task>-<model>/, empty: a leg writes its own Program
# (<task>.bench) and scratch files there; the draft and its check are read from scripts/host-draft/.
# Usage: setup.sh <csv | habit | photo | chip8> <model>      Refuses a folder that already exists.
set -eu
usage="usage: setup.sh <csv | habit | photo | chip8> <model>"
task="${1:?$usage}"
model="${2:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
case "$task" in csv | habit | photo | chip8) ;; *) echo "unknown task $task: csv, habit, photo or chip8"; exit 2 ;; esac
leg="$here/legs/$task-$model"
if [ -e "$leg" ]; then echo "$leg exists already: a leg starts from an empty folder"; exit 2; fi
mkdir -p "$leg"
echo "$leg"
