#!/usr/bin/env bash
# One table for a trial: a row per leg folder under <trial dir>.
# Columns: model, task, checks (passed/total from check.txt, "-" if check.sh has not run), wall seconds
# (wall.txt, "TIMEOUT" on exit 124), difficulty (the first digit 1-5 under the report's "Difficulty"
# heading, "-" when none), guess lines (non-empty lines under the heading that mentions "guess"),
# REPORT.md's size in bytes ("none" when the leg wrote no report).
# Usage: tally.sh <trial dir>
set -u
dir="${1:?usage: tally.sh <trial dir>}"
[ -d "$dir" ] || { echo "no $dir"; exit 2; }

printf '%-9s %-10s %-7s %-8s %-4s %-7s %s\n' model task checks wall diff guesses report
for leg in "$dir"/*/; do
  [ -d "$leg/wb" ] || continue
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
  printf '%-9s %-10s %-7s %-8s %-4s %-7s %s\n' "$model" "$task" "$checks" "$wall" "$diff" "$guesses" "$size"
done
