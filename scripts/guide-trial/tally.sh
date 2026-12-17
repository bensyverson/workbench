#!/usr/bin/env bash
# One table for a trial: a row per leg folder under <trial dir>.
# Columns: run (the trial dir's name), arm (arm.txt; "-" when absent), model, task, checks (passed/total from check.txt, "-" if check.sh has not run), wall seconds
# (wall.txt, "TIMEOUT" on exit 124), difficulty (the first digit 1-5 under the report's "Difficulty"
# heading, "-" when none), guess lines (non-empty lines under the heading that mentions "guess"),
# the blind judge's reads, words and learn scores (median of three calls, shown <median>~<spread>, with a ! after the spread when fewer calls answered than were asked; a single-call record shows the score alone) and the rubric version that gave them (judge.txt; 1 when it names none), REPORT.md's size in bytes ("none" when the leg
# wrote no report), then the measured metrics from transcript.jsonl (metrics.js): input tokens summed over turns
# (cache reads and writes included), the last turn's context size, output tokens (thinking included), `wb` shell calls
# that exited nonzero and 0, and the error percentage ("-" with no transcript or no wb call; a trailing + on out marks a
# lower bound, a Claude leg still running).  The last column is arm B's dream phase in seconds (metrics.js), "-" for arm A. Several trial dirs may be given (both arms): one table, the arm column apart.
# Usage: tally.sh <trial dir> [<trial dir> ...]
set -u
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=lib.sh
. "$here/lib.sh"
[ "$#" -ge 1 ] || { echo "usage: tally.sh <trial dir> [<trial dir> ...]"; exit 2; }
for dir in "$@"; do [ -d "$dir" ] || { echo "no $dir"; exit 2; }; done

printf '%-12s %-4s %-9s %-10s %-7s %-8s %-4s %-7s %-6s %-6s %-6s %-4s %-8s %-8s %-8s %-8s %-6s %-6s %-6s %s\n' run arm model task checks wall diff guesses reads words learn rub report in ctx out wb-err wb-ok err% dream
partial=0
contaminated=0
for dir in "$@"; do
for leg in "$dir"/*/; do
  is_leg "$leg" || continue
  leg="${leg%/}"
  name="$(basename "$leg")"
  run="$leg.run"
  task="${name%-*}"
  model="${name##*-}"
  [ -f "$run/model.txt" ] && model="$(cat "$run/model.txt")"

  checks="-"
  if [ -f "$run/check.txt" ]; then
    checks="$(sed -n 's/^RESULT: \([0-9]*\/[0-9]*\) steps.*/\1/p' "$run/check.txt" | tail -1)"
    [ -n "$checks" ] || checks="-"
  fi

  # A ladder leg whose audit (ladder/audit.js) found a leak or a path outside the folder: a ! after the checks.
  if [ -f "$run/audit.txt" ] && [ "$(head -1 "$run/audit.txt")" = CONTAMINATED ]; then checks="$checks!"; contaminated=1; fi

  wall="-"
  if [ -f "$run/exit.txt" ] && [ "$(cat "$run/exit.txt")" = 124 ]; then
    wall="TIMEOUT"
  elif [ -f "$run/wall.txt" ]; then
    wall="$(cat "$run/wall.txt")"
  fi

  diff="-"
  guesses="-"
  size="none"
  if [ -f "$leg/REPORT.md" ]; then
    size="$(wc -c < "$leg/REPORT.md" | tr -d ' ')"
    diff="$(awk '
      /^#+[ \t]/ { h = (tolower($0) ~ /difficult/); next }
      h && match($0, /[1-5]/) { print substr($0, RSTART, 1); exit }
    ' "$leg/REPORT.md")"
    [ -n "$diff" ] || diff="-"
    guesses="$(awk '
      /^#+[ \t]/ { h = (tolower($0) ~ /guess/); next }
      h && $0 !~ /^[ \t]*$/ { n++ }
      END { print n + 0 }
    ' "$leg/REPORT.md")"
  fi
  # The blind judge's scores (judge.sh), "-" when it has not run.
  reads="-"; words="-"; learn="-"; rub="-"
  if [ -f "$run/judge.txt" ]; then
    reads="$(sed -n 's/^READS: \([1-5-]\) .*/\1/p' "$run/judge.txt" | head -1)"
    words="$(sed -n 's/^WORDS: \([1-5-]\) .*/\1/p' "$run/judge.txt" | head -1)"
    learn="$(sed -n 's/^LEARN: \([1-5-]\) .*/\1/p' "$run/judge.txt" | head -1)"
    rub="$(sed -n 's/^RUBRIC: \([0-9][0-9]*\)$/\1/p' "$run/judge.txt" | head -1)"
    [ -n "$rub" ] || rub=1
    # A record of three calls carries `| spread <n> [...] |`: show the median as <median>~<spread>.
    for k in READS WORDS LEARN; do
      sp="$(sed -n "s/^$k: [1-5] | spread \([0-9]*\) .*/\1/p" "$run/judge.txt" | head -1)"
      if [ -n "$sp" ]; then
        # A trailing ! marks a record from fewer calls than were asked (`] 1/3 |`).
        grep -Eq "^$k: [1-5] \| spread [0-9]+ \[[0-9,]*\] [0-9]+/[0-9]+ \|" "$run/judge.txt" && { sp="$sp!"; partial=1; }
        case "$k" in READS) reads="$reads~$sp";; WORDS) words="$words~$sp";; LEARN) learn="$learn~$sp";; esac
      fi
    done
    [ -n "$reads" ] || reads="-"; [ -n "$words" ] || words="-"; [ -n "$learn" ] || learn="-"
  fi
  # Seven tab-separated fields: in ctx out wb-err wb-ok err% dream; "-" when the transcript is missing.
  metrics="- - - - - - -"
  if [ -s "$run/transcript.jsonl" ]; then
    metrics="$(node "$here/metrics.js" "$run/transcript.jsonl" 2>/dev/null | tr '\t' ' ')"
    [ -n "$metrics" ] || metrics="- - - - - - -"
  fi
  arm="-"
  [ -f "$run/arm.txt" ] && arm="$(cat "$run/arm.txt")"
  # The dream phase is arm B's: an arm A leg reads the help first, so its figure would be the time to open a file.
  [ "$arm" = b ] || metrics="${metrics% *} -"
  printf '%-12s %-4s %-9s %-10s %-7s %-8s %-4s %-7s %-6s %-6s %-6s %-4s %-8s %-8s %-8s %-8s %-6s %-6s %-6s %s\n' "$(basename "${dir%/}")" "$arm" "$model" "$task" "$checks" "$wall" "$diff" "$guesses" "$reads" "$words" "$learn" "$rub" "$size" $metrics
done
done
[ "$contaminated" = 0 ] || echo "! the leg's audit (ladder/audit.js) says it is contaminated: read its findings, never carry it forward (<leg>.run/audit.txt)"
[ "$partial" = 0 ] || echo "! the judge had fewer answering calls than JUDGE_CALLS: that score is thinner than a full one (judge.sh rejudges it)"
