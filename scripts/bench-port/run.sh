#!/bin/sh
# Sets up one leg of the Bench port trial in a fresh directory and runs a fresh `claude -p` there, blind to the repository.
# Usage: scripts/bench-port/run.sh <lens|scene|synth|grotesk> <dir> <model>
#   <lens|scene|synth|grotesk>  the computation to rewrite in Bench
#   <dir>         a fresh directory outside the repository and outside ~/.claude (e.g. /private/tmp/i0KTnc-lens-sonnet)
#   <model>       a model id or alias, e.g. sonnet or haiku (never opus: the dogfood tiers)
#   BENCH_PORT_BUDGET  the leg's spending cap in dollars (claude's --max-budget-usd; default 25)
#   BENCH_PORT_SETUP_ONLY=1  sets the folder up, prints its path and starts no agent
# The leg gets task.md, rules.md, signatures.js, the original JavaScript under original/, the kit's author documentation
# under docs/ (laid out as in the repository so relative links hold), an empty bench/ and check.sh. It gets no reference,
# no oracle and no checker source (setup.js, test/setup.test.js).
# Writes <dir>/transcript.jsonl (the stream-json transcript), <dir>/stderr.txt, <dir>/log.jsonl (one line per checker
# run) and <dir>/wall.txt (start and end, epoch seconds). The prompt is LEG-PROMPT.md's text after its "---" line.
# Adapted from scripts/strings-trial/run.sh (same guards).
set -eu
usage() { echo "usage: run.sh <lens|scene|synth|grotesk> <dir> <model>" >&2; exit 2; }
[ $# -eq 3 ] || usage
TASK=$1
DIR=$2
MODEL=$3
case "$TASK" in lens|scene|synth|grotesk) ;; *) usage ;; esac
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
BP="$REPO/scripts/bench-port"
mkdir -p "$DIR"
node "$BP/setup.js" "$TASK" "$DIR"
if [ "${BENCH_PORT_SETUP_ONLY:-0}" = 1 ]; then echo "$DIR"; exit 0; fi
BRIEF=$(sed -n '/^---$/,$p' "$BP/LEG-PROMPT.md" | sed '1d' | sed "s#<DIR>#$DIR#g")
cd "$DIR"
date +%s > "$DIR/wall.txt"
status=0
claude -p "$BRIEF" --model "$MODEL" --output-format stream-json --verbose \
  --permission-mode acceptEdits --allowedTools "Bash Read Write Edit Glob Grep" \
  --disallowedTools "WebSearch WebFetch Agent" --strict-mcp-config --no-session-persistence \
  --max-budget-usd "${BENCH_PORT_BUDGET:-25}" \
  > "$DIR/transcript.jsonl" 2> "$DIR/stderr.txt" || status=$?
date +%s >> "$DIR/wall.txt"
exit $status
