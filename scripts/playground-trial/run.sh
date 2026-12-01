#!/bin/sh
# Sets up one leg of the Playground trial in a fresh directory and runs a fresh `claude -p` there, blind to the repository.
# Usage: scripts/playground-trial/run.sh <dir> <model>
#   <dir>    a fresh directory outside the repository and outside ~/.claude (e.g. /private/tmp/DxUdMy-sonnet)
#   <model>  a model id or alias, e.g. sonnet or haiku (never opus: the dogfood tiers)
#   PLAYGROUND_BUDGET  the leg's spending cap in dollars (claude's --max-budget-usd; default 15)
#   PLAYGROUND_SETUP_ONLY=1  sets the folder up, prints its path and starts no agent
# The leg gets task.md, rules.md and the kit's author documentation under docs/, laid out as in the repository so
# relative links hold (kit/START.md, kit/API.md, the pages they send an author to, the view contract draft, the
# CPU tier's page); check.sh and hash.sh. No example, no fixture, no reference leg, no checker source is copied: the
# leg is blind to the thing it builds. test/setup.test.js holds this list to those rules.
# Writes <dir>/transcript.jsonl (the stream-json transcript), <dir>/stderr.txt, <dir>/log.jsonl (one line per checker
# run) and <dir>/wall.txt (start and end, epoch seconds). The brief is brief.md's text after its "---" line.
# Adapted from scripts/lens-trial/run.sh (same guards).
set -eu
usage() { echo "usage: run.sh <dir> <model>" >&2; exit 2; }
[ $# -eq 2 ] || usage
DIR=$1
MODEL=$2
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
PT="$REPO/scripts/playground-trial"
mkdir -p "$DIR/docs/kit/docs" "$DIR/docs/project"
for f in START.md API.md define/README.md define/codes.js seam/README.md package/README.md run/README.md view/README.md panel/README.md workbench/README.md page/host/README.md lower/README.md; do
  mkdir -p "$DIR/docs/kit/$(dirname "$f")"
  cp "$REPO/kit/$f" "$DIR/docs/kit/$f"
done
cp "$REPO"/kit/docs/*.md "$DIR/docs/kit/docs/"
cp "$REPO/project/2026-11-29-view-contract-draft.md" "$DIR/docs/project/"
cp "$PT/docs/rules.md" "$DIR/rules.md"
cp "$PT/docs/task.md" "$DIR/task.md"
cat > "$DIR/check.sh" <<EOF
#!/bin/sh
# Checks your folder (the package folder, workbench.js and REPORT.md); exits 1 on a violation. Takes no argument.
PLAYGROUND_TRIAL_LOG=$DIR/log.jsonl exec node $PT/check.js $DIR
EOF
cat > "$DIR/hash.sh" <<EOF
#!/bin/sh
# Rewrites a package folder's wb-package.json "files" with every file's hash: ./hash.sh <folder>
exec node $REPO/scripts/pkg/hash.js "\$@"
EOF
chmod 755 "$DIR/check.sh" "$DIR/hash.sh"
if [ "${PLAYGROUND_SETUP_ONLY:-0}" = 1 ]; then echo "$DIR"; exit 0; fi
BRIEF=$(sed -n '/^---$/,$p' "$PT/brief.md" | sed '1d' | sed "s#<DIR>#$DIR#g")
cd "$DIR"
date +%s > "$DIR/wall.txt"
status=0
claude -p "$BRIEF" --model "$MODEL" --output-format stream-json --verbose \
  --permission-mode acceptEdits --allowedTools "Bash Read Write Edit Glob Grep" \
  --disallowedTools "WebSearch WebFetch Agent" --strict-mcp-config --no-session-persistence \
  --max-budget-usd "${PLAYGROUND_BUDGET:-15}" \
  > "$DIR/transcript.jsonl" 2> "$DIR/stderr.txt" || status=$?
date +%s >> "$DIR/wall.txt"
exit $status
