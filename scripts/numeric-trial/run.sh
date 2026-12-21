#!/usr/bin/env bash
# Runs one leg set up by setup.sh, under a time limit, and writes transcript.jsonl, stderr.txt, wall.txt and exit.txt
# in <leg>.run/. Run it with the sandbox off.
# Usage: run.sh <leg folder> <model>     Env: LEG_TIMEOUT seconds (default 2700).
set -eu
usage="usage: run.sh <leg folder> <model>"
leg="${1:?$usage}"
model="${2:?$usage}"
here="$(cd "$(dirname "$0")" && pwd -P)"
# shellcheck source=../guide-trial/lib.sh
. "$here/../guide-trial/lib.sh"
case "$model" in haiku | sonnet) ;; *) echo "unknown model $model: haiku or sonnet"; exit 2 ;; esac
run="$leg.run"
[ -f "$run/settings.json" ] || { echo "no $run/settings.json: run setup.sh first"; exit 2; }
[ ! -e "$run/transcript.jsonl" ] || { echo "$leg has run already"; exit 2; }
echo "$model" > "$run/model.txt"
cmd=(claude -p --model "$model" --output-format stream-json --verbose --permission-mode dontAsk
  --settings "$run/settings.json" --add-dir "$leg" --setting-sources project --strict-mcp-config
  --disable-slash-commands --disallowedTools WebFetch WebSearch -- "$(cat "$run/prompt.txt")")
start="$(date +%s)"
set +e
(cd "$leg" && PATH="$leg/bin:$PATH" exec perl "$here/../guide-trial/with-timeout.pl" "${LEG_TIMEOUT:-2700}" "${cmd[@]}") \
  > "$run/transcript.jsonl" 2> "$run/stderr.txt" < /dev/null
code=$?
set -e
end_leg_processes "$leg"
echo "$(($(date +%s) - start))" > "$run/wall.txt"
echo "$code" > "$run/exit.txt"
echo "$leg: exit $code after $(cat "$run/wall.txt") s"
