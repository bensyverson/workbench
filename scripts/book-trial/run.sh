#!/usr/bin/env bash
# Runs one blind book leg: guide-trial/run.sh with this task's request plus LEG-NOTE-book.md as the prompt
# (its LEG_PROMPT_FILE). Saves what guide-trial/run.sh saves, in the run folder <leg>.run/.
# Usage: run.sh <task> <model>        model: haiku | sonnet | deepseek | qwen (never Opus)
# Env:   as guide-trial/run.sh (LEG_TIMEOUT, WB_TRIAL_DIR, LEG_DIR); WB_TRIAL_DIR defaults to $HOME/wb-trials/<date>-book.
set -eu
usage="usage: run.sh <task> <model>"
task="${1:?$usage}"
model="${2:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=lib.sh
. "$here/lib.sh"
check_book_task "$task" || exit 2
check_model "$model" || exit 2

trial="$(book_trial_dir)"
leg="$(book_leg_dir "$task" "$model")"
run="$(run_dir "$leg")"
[ -d "$leg/wb" ] || { echo "no $leg/wb: run setup.sh $task $model first"; exit 2; }
[ ! -e "$run/transcript.jsonl" ] || { echo "$leg has run already"; exit 2; }
{
  cat "$here/tasks/$task.md"
  echo
  cat "$here/LEG-NOTE-book.md"
} > "$run/prompt-src.txt"
WB_TRIAL_DIR="$trial" LEG_DIR="$leg" LEG_PROMPT_FILE="$run/prompt-src.txt" exec "$guide_trial/run.sh" "$stand_in_task" "$model"
