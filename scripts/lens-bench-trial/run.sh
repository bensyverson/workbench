#!/bin/sh
# Sets up one leg of the Lens Bench Kit trial in a fresh directory and runs a fresh `claude -p` there, blind to the repository.
# Usage: scripts/lens-bench-trial/run.sh <dir> <model>
#   <dir>    a fresh directory outside the repository and outside ~/.claude (e.g. /private/tmp/p4oZnc-sonnet)
#   <model>  a model id or alias, e.g. sonnet or haiku (never opus: the dogfood tiers)
#   LENS_BUDGET  the leg's spending cap in dollars (claude's --max-budget-usd; default 15)
#   LENS_SETUP_ONLY=1  sets the folder up, prints its path and starts no agent
# The leg gets task.md, rules.md, prescriptions/ (the two prescriptions and the glass table) and the kit's author
# documentation under docs/ (kit/START.md, kit/API.md, the pages they point an author to), laid out as in the
# repository so relative links hold; check.sh, hash.sh and wb.sh. No worked example of a lens, a chart or a data-file
# read goes in (test/setup.test.js holds the folder to that), and kit/API.md's link to the view contract draft is left
# dangling on purpose: the draft discusses Lens Bench designs (a leg's R1 covers a link outside docs/).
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
LB="$REPO/scripts/lens-bench-trial"
mkdir -p "$DIR/docs/kit/docs" "$DIR/prescriptions"
# What kit/START.md, kit/API.md and kit/workbench/README.md send an author to, as files of the kit's own documentation
for f in START.md API.md workbench/README.md workbench/record.md define/README.md define/codes.js seam/README.md package/README.md run/README.md page/host/README.md view/README.md panel/README.md; do
  mkdir -p "$DIR/docs/kit/$(dirname "$f")"
  cp "$REPO/kit/$f" "$DIR/docs/kit/$f"
done
cp "$REPO"/kit/docs/*.md "$DIR/docs/kit/docs/"
cp "$LB/docs/rules.md" "$DIR/rules.md"
cp "$LB/docs/task.md" "$DIR/task.md"
cp "$LB/data/double-gauss.json" "$LB/data/sonnar.json" "$LB/data/glasses.json" "$DIR/prescriptions/"
cat > "$DIR/check.sh" <<EOF
#!/bin/sh
# Checks your folder (the package folder and workbench.js); exits 1 on a violation. Takes no argument.
LENS_BENCH_LOG=$DIR/log.jsonl exec node $LB/check.js $DIR
EOF
cat > "$DIR/hash.sh" <<EOF
#!/bin/sh
# Rewrites a package folder's wb-package.json "files" with every file's hash: ./hash.sh <folder>
exec node $REPO/scripts/pkg/hash.js "\$@"
EOF
cat > "$DIR/wb.sh" <<EOF
#!/bin/sh
# The kit's wb command (check, show, run, preview, help): ./wb.sh <command> <target> ...
exec node $REPO/scripts/wb/wb.js "\$@"
EOF
chmod 755 "$DIR/check.sh" "$DIR/hash.sh" "$DIR/wb.sh"
if [ "${LENS_SETUP_ONLY:-0}" = 1 ]; then echo "$DIR"; exit 0; fi
BRIEF=$(sed -n '/^---$/,$p' "$LB/brief.md" | sed '1d' | sed "s#<DIR>#$DIR#g")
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
