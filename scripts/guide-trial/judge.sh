#!/usr/bin/env bash
# The blind judge: a Sonnet `claude -p`, not told the arm, the model or the leg, scores the language a leg
# delivered for its domain. Input: every .bench file the leg wrote (outside wb/ and bin/, packages included),
# the task's request, and a fixed rubric. Legs are judged one call each, in a shuffled order across arms,
# under opaque ids. Output: <leg>.run/judge.txt, three lines `READS|WORDS|LEARN: <1-5> | <reason>`.
# Usage: judge.sh <trial dir> [<trial dir> ...]     (several dirs, e.g. both arms, are shuffled together)
# Env:   JUDGE_MODEL (default sonnet), JUDGE_MAX_BYTES (per leg, default 60000; longer is cut, with a note).
# Needs `claude` with the sandbox off. Never judges a leg that has judge.txt already.
set -u
[ "$#" -ge 1 ] || { echo "usage: judge.sh <trial dir> [<trial dir> ...]"; exit 2; }
here="$(cd "$(dirname "$0")" && pwd)"
model="${JUDGE_MODEL:-sonnet}"
max="${JUDGE_MAX_BYTES:-60000}"
. "$here/lib.sh"

# The rubric is fixed: change it between trials and the scores are not comparable.
rubric='You are reviewing a small domain-specific language that a programmer designed and used to build one program. You are given the request the programmer was working from, then every source file they wrote in the language (files ending in .bench). You do not know who wrote it, and you cannot run it; judge from the text. Score three criteria from 1 (poor) to 5 (excellent):

READS: Does a Program (the top-level file that says what to build) read like the domain? Would a person who knows the domain but not programming follow what it describes?
WORDS: Are the builder steps, the names a Program is made of, the domain'"'"'s own words, rather than the words of the machinery underneath (frames, buffers, handlers, state plumbing)?
LEARN: Could a person write a new Program for a different request in the same domain, working from one example of a Program here and no other documentation?

Answer with exactly three lines and nothing else, in this form, one reason sentence each:
READS: <1-5> | <one-line reason>
WORDS: <1-5> | <one-line reason>
LEARN: <1-5> | <one-line reason>'

# Collect the legs of every trial dir, then shuffle.
list="$(mktemp)"
work="$(mktemp -d)"
trap 'rm -rf "$list" "$work"' EXIT
for dir in "$@"; do
  [ -d "$dir" ] || { echo "no $dir"; exit 2; }
  for leg in "$dir"/*/; do
    [ -d "${leg%/}/wb" ] || continue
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
  [ ! -e "$out" ] || { echo "$name: judged already"; continue; }
  task="${name%-*}"
  [ -f "$here/tasks/$task.md" ] || { echo "$name: no task file for $task"; continue; }
  mkdir -p "$run"

  src="$work/src.txt"
  : > "$src"
  root="$leg"
  # A leg that delivered only a bundled page.html: judge the sources the page embeds (lib.sh recover_sources).
  if [ -z "$(find "$leg" \( -path "$leg/wb" -o -path "$leg/bin" \) -prune -o -type f -name '*.bench' -print -quit)" ]; then
    recovered="$(recover_sources "$leg")"
    [ -z "$recovered" ] || root="$recovered"
  fi
  while IFS= read -r f; do
    printf '=== file: %s ===\n' "${f#"$root"/}" >> "$src"
    cat "$f" >> "$src"
    printf '\n' >> "$src"
  done < <(find "$root" \( -path "$root/wb" -o -path "$root/bin" \) -prune -o -type f -name '*.bench' -print | LC_ALL=C sort)

  if [ ! -s "$src" ]; then
    printf 'READS: - | no .bench file delivered\nWORDS: - | no .bench file delivered\nLEARN: - | no .bench file delivered\n' > "$out"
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

  # A scratch cwd, no tools, no settings, no session: the judge reads the prompt and answers.
  raw="$(cd "$work" && claude -p --model "$model" --output-format text --tools "" --setting-sources project \
    --strict-mcp-config --disable-slash-commands --no-session-persistence -- "$(cat "$work/prompt.txt")" 2>"$work/err.txt" < /dev/null)"
  lines="$(printf '%s\n' "$raw" | grep -E '^(READS|WORDS|LEARN): ([1-5]|-) \|' | head -3)"
  if [ "$(printf '%s\n' "$lines" | grep -c .)" != 3 ]; then
    echo "$name: the judge did not answer in the three-line form: $(printf '%s' "$raw" | head -c 200)"
    continue
  fi
  printf '%s\n' "$lines" > "$out"
  echo "$name: $(printf '%s\n' "$lines" | cut -d'|' -f1 | tr '\n' ' ')"
done <<< "$shuffled"
exit 0
