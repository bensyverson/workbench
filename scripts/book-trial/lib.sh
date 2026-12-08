#!/usr/bin/env bash
# Shared by setup.sh and run.sh (sourced, never run). Builds on guide-trial's lib.sh: its paths, model check and
# run-folder layout. The tasks here are this folder's, so setup.sh and run.sh hand guide-trial's scripts a
# stand-in task name (`drums`, which only has to exist there) and their own LEG_DIR and LEG_PROMPT_FILE.

book_here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
guide_trial="$book_here/../guide-trial"
# shellcheck source=../guide-trial/lib.sh
. "$guide_trial/lib.sh"
book_repo="$trial_repo"
stand_in_task=drums

# The folder holding one run's legs: $WB_TRIAL_DIR, else $HOME/wb-trials/<date>-book.
book_trial_dir() { echo "${WB_TRIAL_DIR:-$HOME/wb-trials/${WB_TRIAL_DATE:-$(date +%F)}-book}"; }
book_leg_dir() { if [ -n "${LEG_DIR:-}" ]; then echo "$LEG_DIR"; else echo "$(book_trial_dir)/$1-$2"; fi; }

check_book_task() {
  [ -f "$book_here/tasks/$1.md" ] || { echo "unknown task $1: one of $(cd "$book_here/tasks" && ls | sed 's/\.md$//' | tr '\n' ' ')"; return 2; }
}

# The folder a task's workbench is copied from: entry .bench files directly in it, packages/ below.
workbench_src() {
  case "$1" in
    synth-qs) echo "$book_repo/examples/fm-synth" ;;
    lens-book) echo "$book_repo/examples/lens-bench" ;;
    peg-qs) echo "$book_repo/examples/playground" ;;
    model-qs) echo "$book_here/workbenches/model-qs" ;;
  esac
}

# Tasks that ask for the whole book: rule 6 then also demands book/contents.md (the leg holds `.book-full`).
full_book_task() { [ "$1" = lens-book ]; }
