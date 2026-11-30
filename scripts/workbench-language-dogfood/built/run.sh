#!/bin/sh
# Runs one built leg of the workbench language dogfood: a fresh `claude -p`, blind to the repository, then records it.
# Usage: scripts/workbench-language-dogfood/built/run.sh <dir> <studio | press | gauge> <sonnet | haiku>
#   <dir>  a fresh absolute directory outside the repository and ~/.claude, alone in its parent so no other leg is a
#          sibling (e.g. "$(mktemp -d)/leg"). <dir>.kit is made beside it.
#   WBBUILT_BUDGET      the leg's spending cap in dollars (default 15)
#   WBBUILT_SETUP_ONLY  when 1, set the folder up and stop before starting the agent
# Needs the Bash sandbox off (claude -p). Adapted from scripts/workbench-language-dogfood/run.sh.
set -eu
usage() { echo "usage: run.sh <dir> <studio | press | gauge> <sonnet | haiku>" >&2; exit 2; }
[ $# -eq 3 ] || usage
DIR=$1
TASK=$2
MODEL=$3
case "$TASK" in studio|press|gauge) ;; *) usage ;; esac
case "$MODEL" in
  sonnet|haiku) ;;
  *) echo "run.sh: sonnet or haiku only (the dogfood tiers: never opus)" >&2; exit 2 ;;
esac
case "$DIR" in /*) ;; *) echo "run.sh: $DIR is relative; give an absolute path" >&2; exit 2 ;; esac
if [ -e "$DIR" ] || [ -L "$DIR" ]; then echo "run.sh: $DIR exists; give a fresh directory" >&2; exit 2; fi
HERE=$(cd "$(dirname "$0")" && pwd -P)
REPO=$(cd "$HERE/../../.." && pwd -P)
mkdir -p "$(dirname "$DIR")"
DIR="$(cd "$(dirname "$DIR")" && pwd -P)/$(basename "$DIR")"
CLAUDE_HOME=$(cd "$HOME/.claude" 2>/dev/null && pwd -P || echo "$HOME/.claude")
case "$DIR/" in
  "$REPO"/*|"$CLAUDE_HOME"/*) echo "run.sh: $DIR must be outside the repository and ~/.claude" >&2; exit 2 ;;
esac
node "$HERE/setup.js" "$DIR" "$TASK" > /dev/null
if [ "${WBBUILT_SETUP_ONLY:-0}" = 1 ]; then echo "$DIR"; exit 0; fi
BRIEF=$(awk '/^---$/ { n++; next } n == 1' "$HERE/brief.md" | sed "s#<DIR>#$DIR#g")
cd "$DIR"
status=0
claude -p "$BRIEF" --model "$MODEL" --output-format stream-json --verbose \
  --permission-mode acceptEdits --allowedTools "Bash Read Write Edit Glob Grep" \
  --disallowedTools "WebSearch WebFetch Agent" --strict-mcp-config --no-session-persistence \
  --max-budget-usd "${WBBUILT_BUDGET:-15}" \
  > "$DIR/transcript.jsonl" 2> "$DIR/stderr.txt" || status=$?
node "$HERE/record.js" "$DIR" "$TASK" "$MODEL" || echo "run.sh: the leg ran but was not recorded; run record.js by hand" >&2
exit $status
