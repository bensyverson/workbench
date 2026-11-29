#!/bin/sh
# Sets up one leg of the Lens Bench trial in a fresh directory and runs a fresh `claude -p` there, blind to the repository.
# Usage: scripts/lens-trial/run.sh <dir> <model> [draw|view|render]
#   <dir>    a fresh directory outside the repository and outside ~/.claude (e.g. /private/tmp/hM86u4-sonnet)
#   <model>  a model id or alias, e.g. sonnet or haiku (never opus: the dogfood tiers)
#   draw|view  the leg's mode. draw (the default) is the 2026-11-29 run's: the picture is a Draw stage. view is the view
#            contract's leg: docs/view's task and rules (the picture is a declared view), a check.sh in view mode, and
#            the pages kit/API.md sends an author to for views (the host's page, the view contract draft)
#            render is the leg whose views are pure render functions: docs/render's task and rules, a check.sh in
#            render mode (the render check and the generated fuzzer), and the view leg's pages
#   LENS_BUDGET  the leg's spending cap in dollars (claude's --max-budget-usd; default 15)
#   LENS_SETUP_ONLY=1  sets the folder up, prints its path and starts no agent
# The leg gets task.md, rules.md, prescriptions/ (the two prescriptions and the glass table) and the kit's author
# documentation under docs/ (kit/START.md, kit/API.md, the pages they point an author to, the package format draft and
# the controls draft), laid out as in the repository so relative links hold; check.sh and hash.sh.
# Writes <dir>/transcript.jsonl (the stream-json transcript), <dir>/stderr.txt, <dir>/log.jsonl (one line per checker
# run) and <dir>/wall.txt (start and end, epoch seconds). The brief is brief.md's text after its "---" line.
# Adapted from scripts/m4-trial/run.sh (same guards).
set -eu
usage() { echo "usage: run.sh <dir> <model> [draw|view|render]" >&2; exit 2; }
[ $# -eq 2 ] || [ $# -eq 3 ] || usage
DIR=$1
MODEL=$2
MODE=${3:-draw}
case "$MODE" in
  draw|view|render) ;;
  *) echo "run.sh: the mode is draw, view or render, not $MODE" >&2; exit 2 ;;
esac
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
LT="$REPO/scripts/lens-trial"
mkdir -p "$DIR/docs/kit/docs" "$DIR/docs/project" "$DIR/prescriptions"
for f in START.md API.md define/README.md define/codes.js seam/README.md draw/README.md package/README.md compose/README.md run/README.md page/README.md; do
  mkdir -p "$DIR/docs/kit/$(dirname "$f")"
  cp "$REPO/kit/$f" "$DIR/docs/kit/$f"
done
cp "$REPO"/kit/docs/*.md "$DIR/docs/kit/docs/"
cp "$REPO/project/2026-11-25-package-format-draft.md" "$REPO/project/2026-11-27-controls-draft.md" "$DIR/docs/project/"
if [ "$MODE" = view ] || [ "$MODE" = render ]; then
  # What kit/API.md's Views section sends an author to, beyond the list above: the host's page on views (through
  # kit/define's README) and the view contract draft. test/setup.test.js holds this list to API.md's links. No worked
  # view goes in: not examples/views, not the camera trial's frozen Lens package.
  mkdir -p "$DIR/docs/kit/page/host"
  cp "$REPO/kit/page/host/README.md" "$DIR/docs/kit/page/host/README.md"
  cp "$REPO/project/2026-11-29-view-contract-draft.md" "$DIR/docs/project/"
  # kit/view's page, which API.md's Views section links: the markup rules, the gesture attributes, the frame rule as
  # the shell does it, the render check
  mkdir -p "$DIR/docs/kit/view"
  cp "$REPO/kit/view/README.md" "$DIR/docs/kit/view/README.md"
  cp "$LT/docs/$MODE/rules.md" "$DIR/rules.md"
  cp "$LT/docs/$MODE/task.md" "$DIR/task.md"
  CHECK_MODE="--mode $MODE "
else
  cp "$LT/docs/rules.md" "$DIR/rules.md"
  cp "$LT/docs/task.md" "$DIR/task.md"
  CHECK_MODE=
fi
cp "$LT/data/double-gauss.json" "$LT/data/sonnar.json" "$LT/data/glasses.json" "$DIR/prescriptions/"
cat > "$DIR/check.sh" <<EOF
#!/bin/sh
# Checks your folder (the package folder and workbench.js); exits 1 on a violation. Takes no argument.
LENS_TRIAL_LOG=$DIR/log.jsonl exec node $LT/check.js $CHECK_MODE$DIR
EOF
cat > "$DIR/hash.sh" <<EOF
#!/bin/sh
# Rewrites a package folder's wb-package.json "files" with every file's hash: ./hash.sh <folder>
exec node $REPO/scripts/pkg/hash.js "\$@"
EOF
chmod 755 "$DIR/check.sh" "$DIR/hash.sh"
if [ "${LENS_SETUP_ONLY:-0}" = 1 ]; then echo "$DIR"; exit 0; fi
BRIEF=$(sed -n '/^---$/,$p' "$LT/brief.md" | sed '1d' | sed "s#<DIR>#$DIR#g")
cd "$DIR"
date +%s > "$DIR/wall.txt"
status=0
claude -p "$BRIEF" --model "$MODEL" --output-format stream-json --verbose \
  --permission-mode acceptEdits --allowedTools "Bash Read Write Edit Glob Grep" \
  --disallowedTools "WebSearch WebFetch Agent" --strict-mcp-config --no-session-persistence \
  --max-budget-usd "${LENS_BUDGET:-15}" \
  > "$DIR/transcript.jsonl" 2> "$DIR/stderr.txt" || status=$?
date +%s >> "$DIR/wall.txt"
exit $status
