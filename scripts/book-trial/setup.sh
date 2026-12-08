#!/usr/bin/env bash
# Makes a leg's folder for the book trial: guide-trial's leg (the assembled wb/ tree, bin/wb, the Claude sandbox
# settings or opencode.json, all made by guide-trial/setup.sh) plus the task's workbench copied in (entry .bench
# files and packages/ only), BOOK-DRAFT.md, rules.md, check-book.sh and the checker's modules. Prints the folder.
# Usage: setup.sh <task> <model>      Refuses a folder that already exists.
# Env:   as guide-trial/setup.sh; WB_TRIAL_DIR defaults to $HOME/wb-trials/<date>-book.
set -eu
usage="usage: setup.sh <task> <model>"
task="${1:?$usage}"
model="${2:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=lib.sh
. "$here/lib.sh"
check_book_task "$task" || exit 2
check_model "$model" || exit 2

trial="$(book_trial_dir)"
leg="$(book_leg_dir "$task" "$model")"
if [ -e "$leg" ]; then echo "$leg exists already: a leg starts from an empty folder"; exit 2; fi
src="$(workbench_src "$task")"
[ -d "$src" ] || { echo "no workbench at $src"; exit 2; }

WB_TRIAL_DIR="$trial" LEG_DIR="$leg" "$guide_trial/setup.sh" "$stand_in_task" "$model" >/dev/null

cp "$src"/*.bench "$leg/"
cp -R "$src/packages" "$leg/packages"
cp "$here/BOOK-DRAFT.md" "$here/rules.md" "$here/check-book.sh" "$leg/"
cp "$here"/*.mjs "$leg/"
chmod +x "$leg/check-book.sh"
if full_book_task "$task"; then : > "$leg/.book-full"; fi
echo "$task" > "$(run_dir "$leg")/task.txt"
echo "$leg"
