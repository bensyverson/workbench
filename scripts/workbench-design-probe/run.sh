#!/bin/sh
# Runs one leg of the workbench design probe: a fresh `claude -p` in an empty directory, blind to the repository,
# designs a language for workbench clients and writes six clients in it. Then records the leg.
# Usage: scripts/workbench-design-probe/run.sh <dir> <arm> <model>
#   <dir>    a fresh absolute directory outside the repository and outside ~/.claude
#   <arm>    free (any notation), js (one plain JavaScript file of calls), fluent (one builder chain), or
#            kit (the language is built with the kit: its documentation, a task, rules and check.sh; kit-arm/)
#   <model>  sonnet or haiku (never opus: the dogfood tiers)
#   PROBE_BUDGET  the leg's spending cap in dollars (claude's --max-budget-usd; default 5, 15 for kit)
#   PROBE_TASK    kit arm only: another task of kit-arm/ in place of task.md, by its suffix (sheet: task-sheet.md, a
#                 language that is not a workbench); the record is then runs/<date>-kit-<task>-<model>/
#   PROBE_SETUP_ONLY  when 1, set the directory up and stop before starting the agent
# Records runs/<date>-<arm>-<model>/: DESIGN.md, REPORT.md, examples/, REPLY.md (the closing reply),
# transcript.jsonl.gz, stderr.txt, wall.txt (start and end, epoch seconds).
set -eu
usage() { echo "usage: run.sh <dir> <free | js | fluent | kit> <model>" >&2; exit 2; }
[ $# -eq 3 ] || usage
DIR=$1
ARM=$2
MODEL=$3
case "$ARM" in free|js|fluent|kit) ;; *) usage ;; esac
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
if [ "$ARM" = kit ]; then
  # The folder a language-building leg gets, as scripts/lens-trial/run.sh lays it out, less the pages on wiring
  # packages and on the page (compose, run, page, draw): the language the leg builds stands in their place.
  mkdir -p "$DIR/docs/kit/docs"
  for f in START.md API.md define/README.md define/codes.js seam/README.md package/README.md; do
    mkdir -p "$DIR/docs/kit/$(dirname "$f")"
    cp "$REPO/kit/$f" "$DIR/docs/kit/$f"
  done
  cp "$REPO"/kit/docs/*.md "$DIR/docs/kit/docs/"
  TASKFILE="$HERE/kit-arm/task${PROBE_TASK:+-$PROBE_TASK}.md"
  [ -f "$TASKFILE" ] || { echo "run.sh: no task $TASKFILE" >&2; exit 2; }
  cp "$TASKFILE" "$DIR/task.md"
  cp "$HERE/kit-arm/rules.md" "$DIR/"
  {
    echo '#!/bin/sh'
    echo '# Checks your folder (client.dialect.js, client.grammar.js, examples/); exits 1 on a violation. Takes no argument.'
    echo "DEFINE_TRIAL_LOG=$DIR/log.jsonl exec node $REPO/scripts/define-trial/check.js $DIR --lang client"
  } > "$DIR/check.sh"
  chmod 755 "$DIR/check.sh"
  awk '/^---$/ { n++; next } n == 1' "$HERE/kit-arm/brief.md" | sed "s#<DIR>#$DIR#g" > "$OUT/brief.txt"
  BUDGET=${PROBE_BUDGET:-15}
else
  # The arm's paragraph: the lines after its "**<arm>**" heading in brief.md's last section, to the next heading.
  awk -v arm="**$ARM**" '$0 == arm { on = 1; next } /^\*\*(free|js|fluent)\*\*$/ { on = 0 } on' "$HERE/brief.md" | sed '/^$/d' > "$OUT/notation.txt"
  [ -s "$OUT/notation.txt" ] || { echo "run.sh: brief.md has no paragraph for arm $ARM" >&2; exit 2; }
  # The brief: between the first and second "---" lines, with the two placeholders filled.
  awk '/^---$/ { n++; next } n == 1' "$HERE/brief.md" \
    | awk -v f="$OUT/notation.txt" '$0 == "<NOTATION>" { while ((getline line < f) > 0) print line; next } { print }' \
    | sed "s#<DIR>#$DIR#g" > "$OUT/brief.txt"
  BUDGET=${PROBE_BUDGET:-5}
fi
if [ "${PROBE_SETUP_ONLY:-0}" = 1 ]; then echo "$DIR"; exit 0; fi
cd "$DIR"
date +%s > "$OUT/wall.txt"
status=0
claude -p "$(cat "$OUT/brief.txt")" --model "$MODEL" --output-format stream-json --verbose \
  --permission-mode acceptEdits --allowedTools "Bash Read Write Edit Glob Grep" \
  --disallowedTools "WebSearch WebFetch Agent" --strict-mcp-config --no-session-persistence \
  --max-budget-usd "$BUDGET" \
  > "$OUT/transcript.jsonl" 2> "$OUT/stderr.txt" || status=$?
date +%s >> "$OUT/wall.txt"
LEG="$ARM${PROBE_TASK:+-$PROBE_TASK}-$MODEL"
RUN="$HERE/runs/$(date +%Y-%m-%d)-$LEG"
n=2
while [ -e "$RUN" ]; do RUN="$HERE/runs/$(date +%Y-%m-%d)-$LEG-$n"; n=$((n + 1)); done
mkdir -p "$RUN"
cp -R "$DIR"/. "$RUN"/
rm -rf "$RUN/docs" "$RUN/check.sh"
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
