#!/usr/bin/env bash
# The blind judge: a Sonnet `claude -p`, not told the arm, the model or the leg, scores the language a leg
# delivered for its domain. Input: the leg's Program file(s) (lib.sh program_files: the file with the workbench block, else main.bench, else the file
# with a `pub let`, else every .bench outside packages/), then its packages under a "Supporting machinery" heading,
# the task's request, and a fixed rubric. Legs are judged one call each, in a shuffled order across arms,
# under opaque ids. Output: <leg>.run/judge.txt, three lines `READS|WORDS|LEARN: <1-5> | <reason>` and a fourth,
# `RUBRIC: <n>`. Each leg is judged JUDGE_CALLS (3) times; each line holds the median, the spread (max - min) and the
# sorted scores: `READS: 4 | spread 2 [2,4,4] | reason` (an older record `READS: 4 | reason` still reads, with no
# spread). A judge.txt with no RUBRIC line is version 1. A judge.txt of an older version is moved to
# judge.v<n>.txt and the leg rejudged.
# Usage: judge.sh <trial dir> [<trial dir> ...]     (several dirs, e.g. both arms, are shuffled together)
# Env:   JUDGE_MODEL (default sonnet), JUDGE_CALLS (calls per leg, default 3), JUDGE_MAX_BYTES (per leg, default 60000; longer is cut, with a note).
# A partial record (fewer calls answered than asked) is rejudged, and replaced only by a record with more answering calls;
# a call answers when each of READS, WORDS and LEARN is there.
# Needs `claude` with the sandbox off. Never rejudges a leg whose judge.txt is of the current rubric version.
set -u
[ "$#" -ge 1 ] || { echo "usage: judge.sh <trial dir> [<trial dir> ...]"; exit 2; }
here="$(cd "$(dirname "$0")" && pwd)"
model="${JUDGE_MODEL:-sonnet}"
max="${JUDGE_MAX_BYTES:-60000}"
calls="${JUDGE_CALLS-3}"
case "$calls" in
  "" | *[!0-9]* | 0 | 0[0-9]*) echo "JUDGE_CALLS must be a positive whole number (got '$calls')" >&2; exit 2 ;;
esac
. "$here/lib.sh"

# The rubric is fixed: change it between trials and the scores are not comparable. Any change to the rubric text
# or to the files the judge is given (program_files) bumps RUBRIC_VERSION. 1: every .bench file; 2: the Program file
# alone; 3: the Program file, then the packages as supporting machinery that only LEARN may use.
RUBRIC_VERSION=3
rubric='You are reviewing a small domain-specific language that a programmer designed and used to build one program. You are given the request the programmer was working from, then the source file of their Program (a file ending in .bench) and, after it under the heading "Supporting machinery", any package files the Program uses. You do not know who wrote it, and you cannot run it; judge from the text. Judge the Program, not the machinery around it: the language may put machinery (frames, handlers, state) in the same file as the Program, and machinery in the same file as the Program is not marked down; only what the Program itself says, and how it says it, is scored. READS and WORDS judge the Program file only; LEARN may use the supporting files to see how a new Program would be written. Score three criteria from 1 (poor) to 5 (excellent):

READS: Does a Program (the top-level file that says what to build) read like the domain? Would a person who knows the domain but not programming follow what it describes?
WORDS: Are the builder steps, the names a Program is made of, the domain'"'"'s own words, rather than the words of the machinery underneath (frames, buffers, handlers, state plumbing)?
LEARN: Could a person write a new Program for a different request in the same domain, working from one example of a Program here and no other documentation?

Answer with exactly three lines and nothing else, in this form, one reason sentence each:
READS: <1-5> | <one-line reason>
WORDS: <1-5> | <one-line reason>
LEARN: <1-5> | <one-line reason>'

# aggregate <answer file> ...: each file holds one call's three `KEY: <1-5> | <reason>` lines. Prints three lines
# `KEY: <median> | spread <max-min> [<scores, ascending>] | <reason of a call that scored the median>`
# (an even count takes the lower middle). When fewer calls answered than JUDGE_CALLS asked, `<answered>/<asked>`
# follows the bracket: such a record is not a full one, tally flags it and the next run rejudges the leg.
aggregate() {
  awk -v want="$calls" '
    FNR == 1 { calls++ }
    { i = index($0, " | "); split(substr($0, 1, i - 1), k, ": "); key = k[1]; n[key]++; s[key, n[key]] = k[2]; r[key, n[key]] = substr($0, i + 3) }
    END {
      split("READS WORDS LEARN", order, " ")
      for (o = 1; o <= 3; o++) {
        key = order[o]; m = n[key]
        for (i = 1; i <= m; i++) v[i] = s[key, i] + 0
        for (i = 2; i <= m; i++) { x = v[i]; j = i - 1; while (j >= 1 && v[j] > x) { v[j + 1] = v[j]; j-- } v[j + 1] = x }
        med = v[int((m + 1) / 2)]
        list = v[1]; for (i = 2; i <= m; i++) list = list "," v[i]
        why = ""; for (i = 1; i <= m; i++) if (s[key, i] + 0 == med) { why = r[key, i]; break }
        part = (calls < want) ? " " calls "/" want : ""
        printf "%s: %d | spread %d [%s]%s | %s\n", key, med, v[m] - v[1], list, part, why
      }
    }' "$@"
}

# Collect the legs of every trial dir, then shuffle.
list="$(mktemp)"
work="$(mktemp -d)"
trap 'rm -rf "$list" "$work"' EXIT
for dir in "$@"; do
  [ -d "$dir" ] || { echo "no $dir"; exit 2; }
  for leg in "$dir"/*/; do
    is_leg "$leg" || continue
    echo "${leg%/}" >> "$list"
  done
done
shuffled="$(LC_ALL=C sort -R "$list")"

n=0
while IFS= read -r leg; do
  [ -n "$leg" ] || continue
  n=$((n + 1))
  run="$leg.run"
  out="$run/judge.txt"
  name="$(basename "$leg")"
  rejudged=""
  archive=""
  if [ -e "$out" ]; then
    have="$(sed -n 's/^RUBRIC: \([0-9][0-9]*\)$/\1/p' "$out" | head -1)"
    [ -n "$have" ] || have=1
    if [ "$have" -lt "$RUBRIC_VERSION" ]; then
      rejudged=" (rejudged, was rubric $have)"
      archive="v$have"
    elif grep -Eq '^[A-Z]+: [1-5] \| spread [0-9]+ \[[0-9,]*\] [0-9]+/[0-9]+ \|' "$out"; then
      # Fewer calls answered than were asked: keep the partial record beside, judge again.
      archive=partial
      rejudged=" (rejudged, the last record had fewer answering calls than asked)"
    else
      echo "$name: judged already"; continue
    fi
  fi
  task="${name%-*}"
  [ -f "$here/tasks/$task.md" ] || { echo "$name: no task file for $task"; continue; }
  mkdir -p "$run"

  src="$work/src.txt"
  : > "$src"
  root="$leg"
  # A leg that delivered only a bundled page.html: judge the sources the page embeds (lib.sh recover_sources).
  if [ -z "$(bench_files "$leg" | head -1)" ]; then
    recovered="$(recover_sources "$leg")"
    [ -z "$recovered" ] || root="$recovered"
  fi
  while IFS= read -r f; do
    printf '=== file: %s ===\n' "${f#"$root"/}" >> "$src"
    cat "$f" >> "$src"
    printf '\n' >> "$src"
  done < <(program_files "$root")
  supporting="$(supporting_files "$root")"
  if [ -s "$src" ] && [ -n "$supporting" ]; then
    printf 'Supporting machinery: the package files the Program uses. READS and WORDS ignore them; LEARN may use them.\n\n' >> "$src"
    while IFS= read -r f; do
      printf '=== file: %s ===\n' "${f#"$root"/}" >> "$src"
      cat "$f" >> "$src"
      printf '\n' >> "$src"
    done <<< "$supporting"
  fi

  if [ ! -s "$src" ]; then
    [ -z "$rejudged" ] || mv "$out" "$run/judge.$archive.txt"
    printf 'READS: - | no .bench file delivered\nWORDS: - | no .bench file delivered\nLEARN: - | no .bench file delivered\nRUBRIC: %s\n' "$RUBRIC_VERSION" > "$out"
    echo "$name: no .bench"
    continue
  fi
  bytes="$(wc -c < "$src" | tr -d ' ')"
  note=""
  if [ "$bytes" -gt "$max" ]; then
    head -c "$max" "$src" > "$work/cut.txt"
    mv "$work/cut.txt" "$src"
    note="(The source was cut at $max bytes.)"
  fi

  {
    printf '%s\n\nThe request:\n\n' "$rubric"
    cat "$here/tasks/$task.md"
    printf '\n\nSubmission S%s. %s\n\n' "$n" "$note"
    cat "$src"
  } > "$work/prompt.txt"

  # A scratch cwd, no tools, no settings, no session: the judge reads the prompt and answers. Each leg is judged
  # JUDGE_CALLS times (default 3): one call moves a score 1 to 2 points between runs on an unchanged leg.
  rm -f "$work"/answer.*
  got=0
  c=0
  while [ "$c" -lt "$calls" ]; do
    c=$((c + 1))
    raw="$(cd "$work" && claude -p --model "$model" --output-format text --tools "" --setting-sources project \
      --strict-mcp-config --disable-slash-commands --no-session-persistence -- "$(cat "$work/prompt.txt")" 2>"$work/err.txt" < /dev/null)"
    # One call, one answer per key: a call that repeats a key and omits another is no answer (counting lines would pass it).
    lines=""
    keys=0
    for key in READS WORDS LEARN; do
      one="$(printf '%s\n' "$raw" | grep -E "^$key: [1-5] \|" | head -1)"
      [ -z "$one" ] || { keys=$((keys + 1)); lines="${lines:+$lines$'\n'}$one"; }
    done
    if [ "$keys" = 3 ]; then
      got=$((got + 1))
      printf '%s\n' "$lines" > "$work/answer.$got"
    else
      echo "$name: call $c did not answer in the three-line form: $(printf '%s' "$raw" | head -c 200)"
    fi
  done
  [ "$got" -gt 0 ] || continue
  if [ "$archive" = partial ]; then
    # Rejudging a partial record: it is replaced only by one with more answering calls.
    had="$(sed -n '1s#.*\] \([0-9][0-9]*\)/[0-9][0-9]* |.*#\1#p' "$out")"
    if [ -n "$had" ] && [ "$got" -le "$had" ]; then
      echo "$name: kept the record of $had answering call(s): this run got $got"
      continue
    fi
  fi
  lines="$(aggregate "$work"/answer.*)"
  [ -z "$rejudged" ] || mv "$out" "$run/judge.$archive.txt"
  printf '%s\nRUBRIC: %s\n' "$lines" "$RUBRIC_VERSION" > "$out"
  echo "$name: $(printf '%s\n' "$lines" | cut -d'|' -f1,2 | tr '\n' ' ')($got call(s): median, spread)$rejudged"
done <<< "$shuffled"
exit 0
