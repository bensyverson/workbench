#!/bin/sh
# Sets up one leg of the workbench trial in a fresh directory, runs a fresh `claude -p` there, blind to the
# repository, and records it.
# Usage: scripts/workbench-trial/run.sh <dir> <form> <model>
#   <dir>    a fresh directory outside the repository and outside ~/.claude (e.g. /private/tmp/wPQDbH-glue-sonnet)
#   <form>   glue (today's kit/compose glue) or dialect (the one-file workbench Program)
#   <model>  a model id or alias, e.g. sonnet or haiku (never opus: the dogfood tiers)
#   WORKBENCH_BUDGET      the leg's spending cap in dollars (claude's --max-budget-usd; default 10)
#   WORKBENCH_SETUP_ONLY  when 1, set the directory up and stop before starting the agent (<model> is then not used)
# The leg gets task.md, rules.md, the three frozen packages, check.sh and its form's documents under docs/
# (setup.js). It runs under Node: the dialect form's line numbers need V8 (scripts/workbench-dialect-spike/stack.js).
# Writes <dir>/transcript.jsonl (the stream-json transcript), <dir>/stderr.txt, <dir>/log.jsonl (one line per checker
# run) and <dir>/wall.txt (start and end, epoch seconds), then records the leg under runs/<date>-<form>-<model>
# (record.js). The brief is brief.md's text after its "---" line. Adapted from scripts/camera-trial/run.sh (same guards).
set -eu
usage() { echo "usage: run.sh <dir> <glue | dialect> <model>" >&2; exit 2; }
[ $# -eq 3 ] || usage
DIR=$1
FORM=$2
MODEL=$3
case "$FORM" in glue|dialect) ;; *) usage ;; esac
REPO=$(cd "$(dirname "$0")/../.." && pwd -P)
case "$DIR" in
  /*) ;;
  *) echo "run.sh: $DIR is relative; give an absolute path" >&2; exit 2 ;;
esac
if [ -e "$DIR" ] || [ -L "$DIR" ]; then echo "run.sh: $DIR exists; give a fresh directory" >&2; exit 2; fi
ANC=${DIR%/}
TAIL=
while [ ! -d "$ANC" ]; do TAIL="/$(basename "$ANC")$TAIL"; ANC=$(dirname "$ANC"); done
case "$TAIL/" in
  */./*|*/../*) echo "run.sh: $DIR has a '.' or '..' in the part that does not exist yet" >&2; exit 2 ;;
esac
ANC=$(cd "$ANC" && pwd -P)
DIR="${ANC%/}$TAIL"
CLAUDE_HOME=$(cd "$HOME/.claude" 2>/dev/null && pwd -P || echo "$HOME/.claude")
case "$DIR/" in
  "$REPO"/*|"$CLAUDE_HOME"/*) echo "run.sh: $DIR must be outside the repository and ~/.claude" >&2; exit 2 ;;
esac
WT="$REPO/scripts/workbench-trial"
node "$WT/setup.js" "$DIR" "$FORM" > /dev/null
if [ "${WORKBENCH_SETUP_ONLY:-0}" = 1 ]; then echo "$DIR"; exit 0; fi
BRIEF=$(sed -n '/^---$/,$p' "$WT/brief.md" | sed '1d' | sed "s#<DIR>#$DIR#g")
cd "$DIR"
date +%s > "$DIR/wall.txt"
status=0
claude -p "$BRIEF" --model "$MODEL" --output-format stream-json --verbose \
  --permission-mode acceptEdits --allowedTools "Bash Read Write Edit Glob Grep" \
  --disallowedTools "WebSearch WebFetch Agent" --strict-mcp-config --no-session-persistence \
  --max-budget-usd "${WORKBENCH_BUDGET:-10}" \
  > "$DIR/transcript.jsonl" 2> "$DIR/stderr.txt" || status=$?
date +%s >> "$DIR/wall.txt"
node "$WT/record.js" "$DIR" "$FORM" "$MODEL" || echo "run.sh: the leg ran but was not recorded; run record.js by hand" >&2
exit $status
