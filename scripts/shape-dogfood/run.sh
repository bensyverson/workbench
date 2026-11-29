#!/bin/sh
# Runs one paper leg of the recursive shape dogfood: a fresh `claude -p`, blind to the repository, is given the kit's
# documentation and the draft API (draft-api.md) and writes a Grammar and three Programs it cannot run.
# Usage: scripts/shape-dogfood/run.sh <dir> <task> <model>
#   <dir>    a fresh absolute directory outside the repository and outside ~/.claude
#   <task>   boxes (a printed page of nested boxes) or page (the panels of a screen)
#   <model>  sonnet or haiku (never opus: the dogfood tiers)
#   SHAPE_BUDGET  the leg's spending cap in dollars (default 10)
#   PACKET        another packet's folder (draft-api.md, rules.md, brief.md, tasks/, runs/) to run in place of this
#                 one; <task> is then any tasks/<task>.md of it (scripts/stage2-dogfood uses this)
# Records runs/<date>-<task>-<model>/: the hand-in, REPLY.md, metrics.json, brief.txt, transcript.jsonl.gz.
set -eu
usage() { echo "usage: run.sh <dir> <boxes | page> <model>" >&2; exit 2; }
[ $# -eq 3 ] || usage
DIR=$1
TASK=$2
MODEL=$3
case "$MODEL" in *opus*) echo "run.sh: never opus (the dogfood tiers)" >&2; exit 2 ;; esac
case "$DIR" in /*) ;; *) echo "run.sh: $DIR is relative; give an absolute path" >&2; exit 2 ;; esac
if [ -e "$DIR" ] || [ -L "$DIR" ]; then echo "run.sh: $DIR exists; give a fresh directory" >&2; exit 2; fi
REPO=$(cd "$(dirname "$0")/../.." && pwd -P)
HERE=${PACKET:-"$REPO/scripts/shape-dogfood"}
[ -f "$HERE/tasks/$TASK.md" ] || { echo "run.sh: no task $TASK in $HERE/tasks" >&2; usage; }
mkdir -p "$DIR"
DIR=$(cd "$DIR" && pwd -P)
CLAUDE_HOME=$(cd "$HOME/.claude" 2>/dev/null && pwd -P || echo "$HOME/.claude")
case "$DIR/" in
  "$REPO"/*|"$CLAUDE_HOME"/*) rmdir "$DIR"; echo "run.sh: $DIR must be outside the repository and ~/.claude" >&2; exit 2 ;;
esac
mkdir -p "$DIR/docs/kit/docs"
for f in START.md API.md define/README.md; do
  mkdir -p "$DIR/docs/kit/$(dirname "$f")"
  cp "$REPO/kit/$f" "$DIR/docs/kit/$f"
done
cp "$REPO"/kit/docs/*.md "$DIR/docs/kit/docs/"
cp "$HERE/draft-api.md" "$HERE/rules.md" "$DIR/"
cp "$HERE/tasks/$TASK.md" "$DIR/task.md"
OUT=$(mktemp -d)
awk '/^---$/ { n++; next } n == 1' "$HERE/brief.md" | sed "s#<DIR>#$DIR#g" > "$OUT/brief.txt"
cd "$DIR"
status=0
claude -p "$(cat "$OUT/brief.txt")" --model "$MODEL" --output-format stream-json --verbose \
  --permission-mode acceptEdits --allowedTools "Bash Read Write Edit Glob Grep" \
  --disallowedTools "WebSearch WebFetch Agent" --strict-mcp-config --no-session-persistence \
  --max-budget-usd "${SHAPE_BUDGET:-10}" \
  > "$OUT/transcript.jsonl" 2> "$OUT/stderr.txt" || status=$?
RUN="$HERE/runs/$(date +%Y-%m-%d)-$TASK-$MODEL"
n=2
while [ -e "$RUN" ]; do RUN="$HERE/runs/$(date +%Y-%m-%d)-$TASK-$MODEL-$n"; n=$((n + 1)); done
mkdir -p "$RUN"
cp -R "$DIR"/. "$RUN"/
rm -rf "$RUN/docs" "$RUN/draft-api.md" "$RUN/rules.md"
cp "$OUT/brief.txt" "$RUN"/
node -e '
const fs = require("node:fs");
const lines = fs.readFileSync(process.argv[1], "utf8").split("\n").filter(Boolean);
const last = lines.map((l) => { try { return JSON.parse(l); } catch { return null; } }).filter((m) => m && m.type === "result").pop();
fs.writeFileSync(process.argv[2] + "/REPLY.md", (last?.result ?? "(no closing reply)") + "\n");
fs.writeFileSync(process.argv[2] + "/metrics.json", JSON.stringify({ cost: last?.total_cost_usd ?? null, turns: last?.num_turns ?? null, seconds: last ? Math.round(last.duration_ms / 1000) : null }, null, 2) + "\n");
' "$OUT/transcript.jsonl" "$RUN"
gzip -c "$OUT/transcript.jsonl" > "$RUN/transcript.jsonl.gz"
echo "$RUN"
exit $status
