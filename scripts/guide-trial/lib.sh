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

# $WB_BIN names the wb to use instead (a worktree has none; the main checkout's release build can lag its source: the macOS tasks need one that knows `--platform macos`).
main_wb() { echo "${WB_BIN:-$(main_checkout)/target/release/wb}"; }
main_wasm() { echo "$(main_checkout)/target/wasm32-unknown-unknown/release/wb_wasm.wasm"; }

# The arm: a (the help up front), b (dream code first) or e (end to end: nothing pre-placed, the leg installs the release), from $ARM, default a.
trial_arm() { echo "${ARM:-a}"; }
check_arm() {
  case "$(trial_arm)" in
    a | b | e) ;;
    *) echo "unknown ARM $(trial_arm): a, b or e"; return 2 ;;
  esac
}

# The folder holding one run's legs: $WB_TRIAL_DIR, else $HOME/wb-trials/<date>-<arm>, so arms stay apart.
trial_dir() { echo "${WB_TRIAL_DIR:-$HOME/wb-trials/${WB_TRIAL_DATE:-$(date +%F)}-$(trial_arm)}"; }

# A headless task (an empty tasks/<task>.headless beside the request) delivers no page.
is_headless() { [ -f "$trial_here/tasks/$1.headless" ]; }

# A tool task (an empty tasks/<task>.tool beside the request) asks for a program a person runs on their own files and
# names no route: the leg may build it natively, as a batch run or as anything else the guide offers.
is_tool() { [ -f "$trial_here/tasks/$1.tool" ]; }

# A ladder task (tasks/<task>.ladder: one word, the rung's checker, `cad`, `lens`, `lens3d`, `motion` or `tracer`) is a blind page task whose given files
# (tasks/<task>.files/) go in the leg folder, and whose check.sh adds ladder/check-<rung>.js. Arm a only.
is_ladder() { [ -f "$trial_here/tasks/$1.ladder" ]; }
ladder_rung() { tr -d '[:space:]' < "$trial_here/tasks/$1.ladder"; }
# A ladder task whose rung is `tracer-mac` delivers a Mac app the leg exports itself (no page): check.sh builds and runs it.
# Rung 6 (the tracer on an ESP32 under QEMU): a ladder task whose leg delivers a chip folder, not a page, and whose Claude
# sandbox may also read ~/esp (the chip's toolchain). The only task with either difference.
is_esp32() { is_ladder "${1:-}" && [ "$(ladder_rung "$1")" = tracer-esp32 ]; }
is_macapp() { is_ladder "$1" && [ "$(ladder_rung "$1")" = tracer-mac ]; }

# An outside task (tasks/<task>.outside: one word, its checker) is a page that calls outside itself. The leg also gets
# drafts/sequential.md, the unbuilt second way to write it (outside/sequential.md). Arm a only.
is_outside() { [ -f "$trial_here/tasks/$1.outside" ]; }

# A native task (tasks/<task>.native: line one the repo-relative Bench file, line two the Program's prefix in C) gives the
# leg the folder `wb export c` writes from that file, with the source hidden; it delivers main.c, no page.
is_native() { [ -f "$trial_here/tasks/$1.native" ]; }
native_source() { sed -n 1p "$trial_here/tasks/$1.native"; }
# A native task whose third line is `macos <program>` is a Mac app: `wb export c --platform macos --program <program>`.
is_macos() { is_native "$1" && [ "$(sed -n 3p "$trial_here/tasks/$1.native" | cut -d' ' -f1)" = macos ]; }
macos_program() { sed -n 3p "$trial_here/tasks/$1.native" | cut -d' ' -f2; }

# The arm's LEG-NOTE: the fixed paragraph after the request. A headless or native task has one of its own.
leg_note() { # leg_note <task>
  if is_headless "${1:-}"; then echo "$trial_here/LEG-NOTE-headless.md"; return; fi
  if is_tool "${1:-}"; then echo "$trial_here/LEG-NOTE-tool.md"; return; fi
  if is_esp32 "${1:-}"; then echo "$trial_here/LEG-NOTE-esp32.md"; return; fi
  if is_macapp "${1:-}"; then echo "$trial_here/LEG-NOTE-ladder-mac.md"; return; fi
  if is_ladder "${1:-}"; then echo "$trial_here/LEG-NOTE-ladder.md"; return; fi
  if is_outside "${1:-}"; then echo "$trial_here/LEG-NOTE-outside.md"; return; fi
  if is_macos "${1:-}"; then echo "$trial_here/LEG-NOTE-macos.md"; return; fi
  if is_native "${1:-}"; then echo "$trial_here/LEG-NOTE-native.md"; return; fi
  case "$(trial_arm)" in b) echo "$trial_here/LEG-NOTE-b.md" ;; e) echo "$trial_here/LEG-NOTE-e.md" ;; *) echo "$trial_here/LEG-NOTE.md" ;; esac
}

# A leg's folder: $LEG_DIR when set, else <trial dir>/<task>-<model>.
leg_dir() { if [ -n "${LEG_DIR:-}" ]; then echo "$LEG_DIR"; else echo "$(trial_dir)/$1-$2"; fi; }

check_task() {
  [ -f "$trial_here/tasks/$1.md" ] || { echo "unknown task $1: one of $(cd "$trial_here/tasks" && ls ./*.md | sed 's/^\.\///; s/\.md$//' | tr '\n' ' ')"; return 2; }
  if is_headless "$1" && [ "$(trial_arm)" != a ]; then echo "$1 is a headless task: arm a only"; return 2; fi
  if is_native "$1" && [ "$(trial_arm)" != a ]; then echo "$1 is a native task: arm a only"; return 2; fi
  if is_tool "$1" && [ "$(trial_arm)" != a ]; then echo "$1 is a tool task: arm a only"; return 2; fi
  if is_ladder "$1" && [ "$(trial_arm)" != a ]; then echo "$1 is a ladder task: arm a only"; return 2; fi
  if is_outside "$1" && [ "$(trial_arm)" != a ]; then echo "$1 is an outside task: arm a only"; return 2; fi
}

check_model() {
  case "$1" in
    haiku | sonnet | deepseek | qwen) ;;
    # Opus measures the ceiling (does a failure belong to the model or to the kit?), not how an ordinary reader finds
    # the docs, so it runs only when the run says so, and its legs are not tallied with the readers' (Ben, 2026-12-17).
    opus) [ "${WB_CEILING_PROBE:-}" = 1 ] || { echo "Opus never runs a blind leg, except a ceiling probe: WB_CEILING_PROBE=1"; return 2; } ;;
    opus*) echo "unknown model $1: Opus is 'opus'"; return 2 ;;
    *) echo "unknown model $1: haiku, sonnet, deepseek, qwen (or opus as a ceiling probe)"; return 2 ;;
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

# True when the file holds a workbench block: `use workbench { ... }`, a `= Workbench()` chain, or the older
# `workbench <Name>` form. Shared by check.sh (which then runs `wb check`) and program_files.
is_workbench_file() {
  grep -qE '^[[:space:]]*(use[[:space:]]+workbench[[:space:]]*\{|(pub[[:space:]]+)?workbench[[:space:]]+[A-Za-z_]|.*=[[:space:]]*Workbench\(\))' "$1"
}

# Filters paths on stdin (under $1) to those with no ancestor folder, below the root, that is a copy of the wb repo
# (holds .git, SETUP.md or reference/LANGUAGE.md): an arm e leg may clone or curl the tree into its folder.
drop_repo_copies() {
  local root="${1%/}" f d keep
  while IFS= read -r f; do
    keep=1
    d="$(dirname "$f")"
    while [ "$d" != "$root" ] && [ "$d" != / ] && [ "$d" != . ]; do
      if [ -e "$d/.git" ] || [ -f "$d/SETUP.md" ] || [ -f "$d/reference/LANGUAGE.md" ]; then keep=0; break; fi
      d="$(dirname "$d")"
    done
    [ "$keep" = 1 ] && printf '%s\n' "$f"
  done
  return 0
}

# Every .bench in a leg's source root, one path per line, sorted; wb/, bin/, .claude/ and downloads/ (a
# package the request hands over, which checks only inside a packages/ folder) are never read.
bench_files() {
  local root="$1"
  find "$root" \( -path "$root/wb" -o -path "$root/bin" -o -path "$root/.wb-bin" -o -path "$root/.claude" -o -path "$root/downloads" \) -prune -o -type f -name '*.bench' -print | drop_repo_copies "$root" | LC_ALL=C sort
}

# True for a path (relative to the root) inside a packages/ folder.
in_packages() {
  case "$1" in packages/*|*/packages/*) return 0 ;; esac
  return 1
}

# The Program file(s) of a leg's source root, one path per line: the file holding a workbench block, else
# main.bench, else the files holding a `pub let` (the Program a builder chain ends in), else every .bench outside
# packages/; a leg of nothing but packages/ gets those.
program_files() {
  local root="$1" f all=() top=() wbk=() main=() pub=()
  while IFS= read -r f; do all+=("$f"); done < <(bench_files "$root")
  for f in ${all[@]+"${all[@]}"}; do
    in_packages "${f#"$root"/}" && continue
    top+=("$f")
    is_workbench_file "$f" && wbk+=("$f")
    [ "$(basename "$f")" = main.bench ] && main+=("$f")
    grep -qE '^pub[[:space:]]+let[[:space:]]' "$f" && pub+=("$f")
  done
  if [ "${#wbk[@]}" -gt 0 ]; then printf '%s\n' "${wbk[@]}"
  elif [ "${#main[@]}" -gt 0 ]; then printf '%s\n' "${main[0]}"
  elif [ "${#pub[@]}" -gt 0 ]; then printf '%s\n' "${pub[@]}"
  elif [ "${#top[@]}" -gt 0 ]; then printf '%s\n' "${top[@]}"
  elif [ "${#all[@]}" -gt 0 ]; then printf '%s\n' "${all[@]}"
  fi
  return 0
}

# The leg's supporting files: its packages/ .bench files that program_files did not name.
supporting_files() {
  local root="$1" prog f
  prog="$(program_files "$root")"
  while IFS= read -r f; do
    in_packages "${f#"$root"/}" || continue
    printf '%s\n' "$prog" | grep -qxF -- "$f" || printf '%s\n' "$f"
  done < <(bench_files "$root")
  return 0
}

# True for a leg folder in a trial dir: arms a and b hold wb/; an arm e leg starts empty, so its run folder's arm.txt says so.
is_leg() { [ -d "${1%/}/wb" ] || [ -f "${1%/}.run/arm.txt" ]; }

# The wb a check runs: the one the leg installed (arm e), else the leg's bin/wb (arms a and b), else the main checkout's
# release build. Prints "<path>|<which>"; prints nothing when there is none.
leg_wb() {
  local leg="$1"
  if [ -x "$leg/.wb-bin/wb" ]; then echo "$leg/.wb-bin/wb|installed by the leg"
  elif [ -x "$leg/bin/wb" ]; then echo "$leg/bin/wb|pinned copy in the leg's bin/"
  elif [ -x "$(main_wb)" ]; then echo "$(main_wb)|the main checkout's release build"
  fi
}

# A leg's run files (prompt, transcript, timing, checks) live beside the leg folder, never in it.
run_dir() { echo "$1.run"; }

# Ends every process still running with its cwd in (or under) a leg folder, this script and its ancestors apart: a leg
# that started its app and did not end it would leave it on screen. TERM, then KILL a second later.
end_leg_processes() { # end_leg_processes <leg>
  local leg lsof_bin pid keep p n=0
  local pids=()
  leg="$(cd "$1" && pwd -P)"
  lsof_bin="$(command -v lsof || echo /usr/sbin/lsof)"
  keep=" "
  p=$$
  while [ -n "$p" ] && [ "$p" -gt 1 ]; do
    keep="$keep$p "
    p="$(ps -o ppid= -p "$p" | tr -d ' ')"
  done
  while IFS= read -r pid; do
    case "$keep" in *" $pid "*) ;; *) pids+=("$pid") ;; esac
  done < <("$lsof_bin" -d cwd -Fpn 2>/dev/null | awk -v leg="$leg" '
    /^p/ { pid = substr($0, 2) }
    /^n/ { d = substr($0, 2); if (d == leg || index(d, leg "/") == 1) print pid }')
  [ "${#pids[@]}" -gt 0 ] || return 0
  for pid in "${pids[@]}"; do kill -TERM "$pid" 2>/dev/null && n=$((n + 1)); done
  sleep 1
  for pid in "${pids[@]}"; do kill -KILL "$pid" 2>/dev/null || true; done
  echo "ended $n processes the leg left running in $leg"
}
