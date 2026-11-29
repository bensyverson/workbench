#!/bin/sh
# Runs one leg of the workbench design probe: a fresh `claude -p` in an empty directory, blind to the repository,
# designs a language for workbench clients and writes six clients in it. Then records the leg.
# Usage: scripts/workbench-design-probe/run.sh <dir> <arm> <model>
#   <dir>    a fresh absolute directory outside the repository and outside ~/.claude
#   <arm>    free (any notation) or js (one plain JavaScript file of calls)
#   <model>  sonnet or haiku (never opus: the dogfood tiers)
#   PROBE_BUDGET  the leg's spending cap in dollars (claude's --max-budget-usd; default 5)
# Records runs/<date>-<arm>-<model>/: DESIGN.md, REPORT.md, examples/, REPLY.md (the closing reply),
# transcript.jsonl.gz, stderr.txt, wall.txt (start and end, epoch seconds).
set -eu
usage() { echo "usage: run.sh <dir> <free | js> <model>" >&2; exit 2; }
[ $# -eq 3 ] || usage
DIR=$1
ARM=$2
MODEL=$3
case "$ARM" in free|js) ;; *) usage ;; esac
case "$MODEL" in *opus*) echo "run.sh: never opus (the dogfood tiers)" >&2; exit 2 ;; esac
case "$DIR" in /*) ;; *) echo "run.sh: $DIR is relative; give an absolute path" >&2; exit 2 ;; esac
if [ -e "$DIR" ] || [ -L "$DIR" ]; then echo "run.sh: $DIR exists; give a fresh directory" >&2; exit 2; fi
REPO=$(cd "$(dirname "$0")/../.." && pwd -P)
HERE="$REPO/scripts/workbench-design-probe"
mkdir -p "$DIR"
DIR=$(cd "$DIR" && pwd -P)
CLAUDE_HOME=$(cd "$HOME/.claude" 2>/dev/null && pwd -P || echo "$HOME/.claude")
case "$DIR/" in
  "$REPO"/*|"$CLAUDE_HOME"/*) rmdir "$DIR"; echo "run.sh: $DIR must be outside the repository and ~/.claude" >&2; exit 2 ;;
esac
OUT=$(mktemp -d)
# The arm's paragraph: the lines after its "**<arm>**" heading in brief.md's last section, to the next heading.
awk -v arm="**$ARM**" '$0 == arm { on = 1; next } /^\*\*(free|js)\*\*$/ { on = 0 } on' "$HERE/brief.md" | sed '/^$/d' > "$OUT/notation.txt"
[ -s "$OUT/notation.txt" ] || { echo "run.sh: brief.md has no paragraph for arm $ARM" >&2; exit 2; }
# The brief: between the first and second "---" lines, with the two placeholders filled.
awk '/^---$/ { n++; next } n == 1' "$HERE/brief.md" \
  | awk -v f="$OUT/notation.txt" '$0 == "<NOTATION>" { while ((getline line < f) > 0) print line; next } { print }' \
  | sed "s#<DIR>#$DIR#g" > "$OUT/brief.txt"
cd "$DIR"
date +%s > "$OUT/wall.txt"
status=0
claude -p "$(cat "$OUT/brief.txt")" --model "$MODEL" --output-format stream-json --verbose \
  --permission-mode acceptEdits --allowedTools "Bash Read Write Edit Glob Grep" \
  --disallowedTools "WebSearch WebFetch Agent" --strict-mcp-config --no-session-persistence \
  --max-budget-usd "${PROBE_BUDGET:-5}" \
  > "$OUT/transcript.jsonl" 2> "$OUT/stderr.txt" || status=$?
date +%s >> "$OUT/wall.txt"
RUN="$HERE/runs/$(date +%Y-%m-%d)-$ARM-$MODEL"
n=2
while [ -e "$RUN" ]; do RUN="$HERE/runs/$(date +%Y-%m-%d)-$ARM-$MODEL-$n"; n=$((n + 1)); done
mkdir -p "$RUN"
cp -R "$DIR"/. "$RUN"/
cp "$OUT/brief.txt" "$OUT/wall.txt" "$OUT/stderr.txt" "$RUN"/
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
