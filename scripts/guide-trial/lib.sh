#!/usr/bin/env bash
# Shared by setup.sh, run.sh, check.sh and tally.sh (sourced, never run).

trial_here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
trial_repo="$(cd "$trial_here/../.." && pwd)"

# The main checkout holds the built binaries (a worktree has no target/). WB_MAIN overrides.
main_checkout() {
  if [ -n "${WB_MAIN:-}" ]; then echo "$WB_MAIN"; return; fi
  local common
  common="$(git -C "$trial_repo" rev-parse --path-format=absolute --git-common-dir 2>/dev/null || true)"
  if [ -n "$common" ]; then dirname "$common"; else echo "$trial_repo"; fi
}

main_wb() { echo "$(main_checkout)/target/release/wb"; }
main_wasm() { echo "$(main_checkout)/target/wasm32-unknown-unknown/release/wb_wasm.wasm"; }

# The arm: a (the help up front) or b (dream code first), from $ARM, default a.
trial_arm() { echo "${ARM:-a}"; }
check_arm() {
  case "$(trial_arm)" in
    a | b) ;;
    *) echo "unknown ARM $(trial_arm): a or b"; return 2 ;;
  esac
}

# The folder holding one run's legs: $WB_TRIAL_DIR, else $HOME/wb-trials/<date>-<arm>, so arms stay apart.
trial_dir() { echo "${WB_TRIAL_DIR:-$HOME/wb-trials/${WB_TRIAL_DATE:-$(date +%F)}-$(trial_arm)}"; }

# The arm's LEG-NOTE: the fixed paragraph after the request.
leg_note() { if [ "$(trial_arm)" = b ]; then echo "$trial_here/LEG-NOTE-b.md"; else echo "$trial_here/LEG-NOTE.md"; fi; }

# A leg's folder: $LEG_DIR when set, else <trial dir>/<task>-<model>.
leg_dir() { if [ -n "${LEG_DIR:-}" ]; then echo "$LEG_DIR"; else echo "$(trial_dir)/$1-$2"; fi; }

check_task() {
  [ -f "$trial_here/tasks/$1.md" ] || { echo "unknown task $1: one of $(cd "$trial_here/tasks" && ls | sed 's/\.md$//' | tr '\n' ' ')"; return 2; }
}

check_model() {
  case "$1" in
    haiku | sonnet | deepseek | qwen) ;;
    opus*) echo "Opus never runs a blind leg"; return 2 ;;
    *) echo "unknown model $1: haiku, sonnet, deepseek or qwen"; return 2 ;;
  esac
}

# A leg that delivered a bundled page.html and no .bench: write the Bench sources the page embeds (recover.js) into
# <leg>.run/recovered/ (never into the leg folder) and print that folder; print nothing when the page holds none.
# Shared by check.sh and judge.sh so both read the same files.
recover_sources() {
  local leg="$1" dest="$1.run/recovered"
  [ -f "$leg/page.html" ] || return 0
  rm -rf "$dest"
  [ "$(node "$trial_here/recover.js" "$leg/page.html" "$dest" 2>/dev/null)" -gt 0 ] 2>/dev/null && echo "$dest"
  return 0
}

# A leg's run files (prompt, transcript, timing, checks) live beside the leg folder, never in it.
run_dir() { echo "$1.run"; }
