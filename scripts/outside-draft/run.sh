#!/usr/bin/env bash
# Runs one leg that setup.sh made, in its folder, under a time limit. Writes prompt.txt, transcript.jsonl,
# stderr.txt, wall.txt, exit.txt and model.txt into <leg>.run/. Usage: run.sh <leg folder> <task> <model>
# Env: LEG_TIMEOUT seconds (default 2700).
set -eu
usage="usage: run.sh <leg folder> <task> <model>"
leg="${1:?$usage}"
task="${2:?$usage}"
model="${3:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
case "$model" in haiku | sonnet) ;; *) echo "a model is haiku or sonnet"; exit 2 ;; esac
run="$leg.run"
[ -f "$run/settings.json" ] || { echo "no $run/settings.json: setup.sh makes it"; exit 2; }
[ ! -e "$run/transcript.jsonl" ] || { echo "$leg has run already"; exit 2; }
{ cat "$here/tasks/$task.md"; cat "$here/LEG-NOTE.md"; } > "$run/prompt.txt"
echo "$model" > "$run/model.txt"
cmd=(claude -p --model "$model" --output-format stream-json --verbose
  --permission-mode dontAsk --settings "$run/settings.json" --add-dir "$leg"
  --setting-sources project --strict-mcp-config --disable-slash-commands
  --disallowedTools WebFetch WebSearch -- "$(cat "$run/prompt.txt")")
start="$(date +%s)"
set +e
(cd "$leg" && PATH="$leg/bin:$PATH" exec perl "$here/../guide-trial/with-timeout.pl" "${LEG_TIMEOUT:-2700}" "${cmd[@]}") \
  > "$run/transcript.jsonl" 2> "$run/stderr.txt" < /dev/null
code=$?
set -e
echo "$(($(date +%s) - start))" > "$run/wall.txt"
echo "$code" > "$run/exit.txt"
echo "$leg: exit $code after $(cat "$run/wall.txt") s"
