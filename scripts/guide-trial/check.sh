#!/usr/bin/env bash
# Mechanical checks of what a guide-trial leg delivered. It cannot judge quality: a page that passes
# every step may still be the wrong thing, or an ugly one. Read shot.png and the REPORT.
#   1. every entry .bench (any .bench outside a packages/ folder, wb/, bin/ and downloads/) passes `wb bench check`;
#      one that holds a `workbench` block also passes `wb check`
#   2. page.html exists, or `wb bundle` makes one from the entry file
#      A native task (tasks/<task>.native) has no Bench: native/check.js compiles main.c with -Wall -Wextra -Werror,
#      runs it on the task's scenarios against `wb run`'s text, and replays its recorded run (tree and c).
#   3. `wb run <entry> --diagnostics --layouts < /dev/null` exits 0: no error row (a layout finding is
#      information only and never fails a leg); and a headless load (sleepy, kept for what a browser
#      shows): no console error or warning; shot.png is written
# Prints PASS/FAIL per step and a last line `RESULT: <n>/<m> steps passed`; exit 1 when any failed.
# Usage: check.sh <leg folder>      Needs `sleepy` (headless WebKit) with the sandbox off.
#        check.sh --recheck <leg folder> [<leg folder> ...]
#   reruns the checks on legs that were checked already (say, before their sources were recoverable) and rewrites only
#   what a check writes: <leg>.run/check.txt (and recovered/), shot.png and page-made.html. Prints each leg's old and
#   new RESULT line; a leg with no check.txt is refused (check it plainly), and exit 1 when any still fails.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
if [ "${1:-}" = --recheck ]; then
  shift
  [ "$#" -ge 1 ] || { echo "usage: check.sh --recheck <leg folder> [<leg folder> ...]"; exit 2; }
  for l in "$@"; do
    [ -f "$l.run/check.txt" ] || { echo "$l: no $l.run/check.txt: it was never checked; run check.sh $l"; exit 2; }
  done
  rc=0
  for l in "$@"; do
    echo "== $(basename "$l")"
    echo "was: $(grep '^RESULT:' "$l.run/check.txt" | tail -1 | cut -c1-40)"
    bash "$0" "$l" > /dev/null || rc=1
    echo "now: $(grep '^RESULT:' "$l.run/check.txt" | tail -1 | cut -c1-40)"
  done
  exit "$rc"
fi
leg="${1:?usage: check.sh <leg folder>}"
. "$here/lib.sh"
leg="$(cd "$leg" && pwd)"
found="$(leg_wb "$leg")"
wb="${found%%|*}"
is_leg "$leg" && [ -n "$found" ] && [ -x "$wb" ] || { echo "no wb for $leg: not a leg folder (no .wb-bin/wb or bin/wb, and no release build in the main checkout)"; exit 2; }

pass=0
total=0
mkdir -p "$leg.run"
log="$leg.run/check.txt"
: > "$log"
echo "wb: $wb (${found#*|})" | tee -a "$log"
step() { # step <PASS|FAIL> <text>
  total=$((total + 1))
  if [ "$1" = PASS ]; then pass=$((pass + 1)); fi
  echo "$1 $2" | tee -a "$log"
}

# A native leg delivers main.c and REPORT.md, no Bench: native/check.js builds and runs it (a lib.sh is_native task).
if [ "$(cat "$leg.run/deliverable.txt" 2>/dev/null)" = native ]; then
  [ -f "$leg/REPORT.md" ] && step PASS "REPORT.md exists" || step FAIL "REPORT.md missing"
  checker=check.js
  is_macos "$(cat "$leg.run/native.txt")" && checker=check-macos.js
  nout="$(node "$here/native/$checker" "$leg" "$wb" "$(cat "$leg.run/native.txt")" "$trial_repo" "$leg.run" 2>&1)" || true
  while IFS= read -r line; do
    case "$line" in
      PASS\ *) step PASS "${line#PASS }" ;;
      FAIL\ *) step FAIL "${line#FAIL }" ;;
      SKIP\ *) echo "$line" | tee -a "$log" ;;
      *) [ -z "$line" ] || step FAIL "native/check.js: $line" ;;
    esac
  done <<< "$nout"
  result="RESULT: $pass/$total steps passed (mechanical only: read main.c and REPORT.md; the output checks use $(cat "$leg.run/native.txt")'s scenarios)"
  echo "$result" | tee -a "$log"
  [ "$pass" = "$total" ]
  exit $?
fi

# A Mac app a ladder leg exported itself (tasks/tracer-mac.ladder): REPORT.md, then ladder/check-tracer-mac.js builds and runs it.
# It has no page, so the page steps below do not apply; PASS and FAIL lines are steps, NOTE lines are findings.
if [ "$(cat "$leg.run/deliverable.txt" 2>/dev/null)" = macapp ]; then
  [ -f "$leg/REPORT.md" ] && step PASS "REPORT.md exists" || step FAIL "REPORT.md missing"
  while IFS= read -r line; do
    case "$line" in
      PASS\ *) step PASS "${line#PASS }" ;;
      FAIL\ *) step FAIL "${line#FAIL }" ;;
      NOTE\ *) echo "$line" | tee -a "$log" ;;
      *) [ -z "$line" ] || step FAIL "ladder/check-tracer-mac.js: $line" ;;
    esac
  done < <(node "$here/ladder/check-tracer-mac.js" "$leg" "$wb" "" "$leg.run" 2>&1)
  result="RESULT: $pass/$total steps passed (mechanical only: read main.c and REPORT.md; the speed is the main thread's to time)"
  echo "$result" | tee -a "$log"
  [ "$pass" = "$total" ]
  exit $?
fi

# A tool leg chose its own route (a native main.c, a Bench file run by wb, anything): the checks cannot assume
# Bench source, so they ask only that run.sh and REPORT.md exist. The leg's run.sh is read and run by hand.
if [ "$(cat "$leg.run/deliverable.txt" 2>/dev/null)" = tool ]; then
  for f in run.sh REPORT.md; do
    if [ -f "$leg/$f" ]; then step PASS "$f exists"; else step FAIL "$f missing"; fi
  done
  result="RESULT: $pass/$total steps passed (mechanical only: read REPORT.md and run.sh, run it by hand on a CSV, and note which route the leg took)"
  echo "$result" | tee -a "$log"
  [ "$pass" = "$total" ]
  exit $?
fi

# A rung 6 leg (tasks/tracer-esp32) delivers a Bench Program, a chip/ folder and computer.txt, not a page: the page steps
# do not apply, and ladder/check-tracer-esp32.js (6.1 to 6.5) is the whole check. It runs the leg's chip/run.sh in a copy.
if [ "$(cat "$leg.run/deliverable.txt" 2>/dev/null)" = esp32 ]; then
  [ -f "$leg/REPORT.md" ] && step PASS "REPORT.md exists" || step FAIL "REPORT.md missing"
  esp_entry="$(program_files "$leg" | head -1)"
  if [ -z "$esp_entry" ]; then
    step FAIL "no .bench file written"
  else
    while IFS= read -r line; do
      case "$line" in
        PASS\ *) step PASS "${line#PASS }" ;;
        FAIL\ *) step FAIL "${line#FAIL }" ;;
        NOTE\ *) echo "$line" | tee -a "$log" ;;
        *) [ -z "$line" ] || step FAIL "ladder/check-tracer-esp32.js: $line" ;;
      esac
    done < <(node "$here/ladder/check-tracer-esp32.js" "$leg" "$wb" "$esp_entry" "$leg.run" 2>&1)
  fi
  result="RESULT: $pass/$total steps passed (mechanical only: 6.2 is pending without ~/esp; read the picture and REPORT.md's sixth section)"
  echo "$result" | tee -a "$log"
  [ "$pass" = "$total" ]
  exit $?
fi

# Entry files: .bench outside packages/, wb/ and bin/, sorted.
entries=()
while IFS= read -r f; do entries+=("$f"); done < <(find "$leg" \( -path "$leg/wb" -o -path "$leg/bin" -o -path "$leg/.wb-bin" -o -path "$leg/downloads" -o -name packages \) -prune -o -type f -name '*.bench' -print | drop_repo_copies "$leg" | LC_ALL=C sort)

# A leg that delivered only a bundled page.html (worked in $TMPDIR, say): check the sources the page embeds, written
# to <leg>.run/recovered/, entries named "recovered/<file>" so the log says where they came from.
bench_root="$leg"
if [ "${#entries[@]}" = 0 ]; then
  recovered="$(recover_sources "$leg")"
  if [ -n "$recovered" ]; then
    bench_root="$recovered"
    while IFS= read -r f; do entries+=("$f"); done < <(find "$recovered" -name packages -prune -o -type f -name '*.bench' -print | LC_ALL=C sort)
  fi
fi

if [ "${#entries[@]}" = 0 ]; then
  step FAIL "no .bench file written"
else
  for f in "${entries[@]}"; do
    rel="${f#"$bench_root"/}"
    [ "$bench_root" = "$leg" ] || rel="recovered/$rel"
    if out="$("$wb" bench check "$f" 2>&1)"; then
      step PASS "bench check $rel"
    else
      step FAIL "bench check $rel: $(printf '%s' "$out" | head -3 | tr '\n' ' ' | cut -c1-240)"
    fi
    if is_workbench_file "$f"; then
      if out="$("$wb" check "$f" 2>&1)"; then
        step PASS "wb check $rel"
      else
        step FAIL "wb check $rel: $(printf '%s' "$out" | head -3 | tr '\n' ' ' | cut -c1-240)"
      fi
    fi
  done
fi

# A headless task delivers no page: its script and report must exist. The script is the leg's own code,
# so it is read and run by hand, never here.
if [ "$(cat "$leg.run/deliverable.txt" 2>/dev/null)" = headless ]; then
  for f in run.sh REPORT.md; do
    if [ -f "$leg/$f" ]; then step PASS "$f exists"; else step FAIL "$f missing"; fi
  done
  result="RESULT: $pass/$total steps passed (mechanical only: run run.sh by hand and check its output; read REPORT.md)"
  echo "$result" | tee -a "$log"
  [ "$pass" = "$total" ]
  exit $?
fi

# The entry: main.bench, else the shallowest file, else the first.
entry=""
if [ "${#entries[@]}" -gt 0 ]; then
  entry="${entries[0]}"
  for f in "${entries[@]}"; do
    [ "$(basename "$f")" = main.bench ] && entry="$f" && break
  done
fi

page="$leg/page.html"
made=""
if [ -f "$page" ]; then
  step PASS "page.html exists ($(wc -c < "$page" | tr -d ' ') bytes)"
elif [ -n "$entry" ]; then
  if out="$("$wb" bundle "$entry" --out "$leg/page-made.html" 2>&1)"; then
    page="$leg/page-made.html"
    made=" (made by wb bundle from ${entry#"$leg"/}; the leg left none)"
    step FAIL "page.html missing$made"
  else
    step FAIL "page.html missing and wb bundle failed: $(printf '%s' "$out" | head -3 | tr '\n' ' ' | cut -c1-240)"
    page=""
  fi
else
  step FAIL "page.html missing and no entry file to bundle"
fi

# The page's own diagnostics, as `wb run` computes them with no browser: an error row fails the leg, a layout
# finding (information, Ben 2026-12-08) never does. wb run exits 0 on notes, warnings and layout findings, 1 on a
# failed command (here the diagnostics' error rows) or a file that does not check, 5 with no core to run.
run_entry=""
if [ "${#entries[@]}" -gt 0 ]; then
  run_entry="$(program_files "$bench_root" | head -1)"
  [ -n "$run_entry" ] || run_entry="$entry"
fi
if [ -z "$run_entry" ]; then
  step FAIL "page diagnostics: no entry file for wb run"
else
  run_rel="${run_entry#"$bench_root"/}"
  run_status=0
  run_out="$("$wb" run "$run_entry" --diagnostics --layouts < /dev/null 2>&1)" || run_status=$?
  if [ "$run_status" = 0 ]; then
    step PASS "page diagnostics: wb run $run_rel --diagnostics --layouts: no error rows ($(printf '%s\n' "$run_out" | grep -c 'note' || true) note line(s))"
  else
    step FAIL "page diagnostics: wb run $run_rel exited $run_status: $(printf '%s\n' "$run_out" | grep -E '(^|[[:space:]])(error|[A-Z][0-9]{3})' | head -4 | tr -s ' \n' ' ' | cut -c1-300)"
  fi
fi

if [ -n "$page" ]; then
  if ! command -v sleepy >/dev/null 2>&1; then
    step FAIL "headless load: sleepy is not installed"
  else
    url="file://$page"
    # The page checks its files after it first paints; wait past that, as page-cadence does by time. 10 s, not 4: a heavy Program
    # (three lenses cut in half) was still checking at 4 s, and then drew its panes after the status line said ok, so shot.png caught
    # only the editor (the 2026-12-17 rung 3 Haiku leg).
    wait=(--wait-for 'js:performance.now()>10000' --budget 30000)
    # The page prints each finding to the console; a note (a layout finding, Ben 2026-12-08) is information, not a failure.
    if con="$(sleepy console "$url" "${wait[@]}" --format text 2>&1)"; then
      bad="$(printf '%s\n' "$con" | grep -E '^(error|warn)' || true)"
      if [ -f "$leg.run/outside.txt" ]; then
        bad="$(printf '%s\n' "$bad" | node "$here/outside/console.js" "$(cat "$leg.run/outside.txt")")"
      fi
      notes="$(printf '%s\n' "$con" | grep -c '^info' || true)"
      if [ -z "$bad" ]; then
        step PASS "console: no errors or warnings ($notes note(s))"
      else
        step FAIL "console: $(printf '%s' "$bad" | tr -s ' \n' ' ' | cut -c1-300)"
      fi
    else
      step FAIL "console: sleepy failed: $(printf '%s' "$con" | head -2 | tr '\n' ' ' | cut -c1-200)"
    fi
    if sleepy shot "$url" "${wait[@]}" --size 1280x800 --out "$leg/shot.png" >/dev/null 2>&1; then
      step PASS "screenshot shot.png"
    else
      step FAIL "screenshot failed"
    fi
  fi
fi

# A ladder task (tasks/<task>.ladder): the rung's own checks (ladder/check-<rung>.js: the text contract, the oracles, the adapter's probe when it ran).
# PASS and FAIL lines are steps; NOTE lines are findings the log keeps and the count leaves out.
if [ -f "$leg.run/ladder.txt" ]; then
  rung="$(cat "$leg.run/ladder.txt")"
  if [ -z "$run_entry" ]; then
    step FAIL "ladder $rung checks: no Program file"
  else
    while IFS= read -r line; do
      case "$line" in
        PASS\ *) step PASS "${line#PASS }" ;;
        FAIL\ *) step FAIL "${line#FAIL }" ;;
        NOTE\ *) echo "$line" | tee -a "$log" ;;
        *) [ -z "$line" ] || step FAIL "ladder/check-$rung.js: $line" ;;
      esac
    done < <(node "$here/ladder/check-$rung.js" "$leg" "$wb" "$run_entry" "$leg.run" 2>&1)
  fi
fi

# An outside task (tasks/<task>.outside): the checks of its calls (outside/check-<task>.js), on copies of the leg's sources.
if [ -f "$leg.run/outside.txt" ]; then
  task="$(cat "$leg.run/outside.txt")"
  if [ -z "$run_entry" ]; then
    step FAIL "outside $task checks: no Program file"
  else
    while IFS= read -r line; do
      case "$line" in
        PASS\ *) step PASS "${line#PASS }" ;;
        FAIL\ *) step FAIL "${line#FAIL }" ;;
        NOTE\ *) echo "$line" | tee -a "$log" ;;
        *) [ -z "$line" ] || step FAIL "outside/check-$task.js: $line" ;;
      esac
    done < <(node "$here/outside/check-$task.js" "$leg" "$wb" "$run_entry" "$leg.run" 2>&1)
  fi
fi

result="RESULT: $pass/$total steps passed (mechanical only: a pass does not mean the page is good; read shot.png and REPORT.md)"
echo "$result" | tee -a "$log"
[ "$pass" = "$total" ]
