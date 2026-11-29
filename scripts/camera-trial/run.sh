#!/bin/sh
# Sets up one leg of the camera trial in a fresh directory and runs a fresh `claude -p` there, blind to the repository.
# Usage: scripts/camera-trial/run.sh <dir> <model>
#   <dir>    a fresh directory outside the repository and outside ~/.claude (e.g. /private/tmp/AQdd7m-camera-sonnet)
#   <model>  a model id or alias, e.g. sonnet or haiku (never opus: the dogfood tiers)
#   CAMERA_BUDGET      the leg's spending cap in dollars (claude's --max-budget-usd; default 15)
#   CAMERA_SETUP_ONLY  when 1, set the directory up and stop before starting the agent (<model> is then not used)
# The leg gets task.md, rules.md, checks.json, the frozen Lens package as lensbench/, and the kit's author
# documentation under docs/ (kit/START.md, kit/API.md, the pages they point an author to, the package format draft and
# the controls draft), laid out as in the repository so relative links hold; check.sh and hash.sh.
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
CT="$REPO/scripts/camera-trial"
mkdir -p "$DIR/docs/kit/docs" "$DIR/docs/project"
# The kit's author documentation. The views a leg declares and places are documented in kit/API.md and in the define,
# compose and page/host READMEs: when a page API.md names is not in this list, add it here.
for f in START.md API.md define/README.md define/codes.js seam/README.md draw/README.md package/README.md compose/README.md run/README.md page/README.md page/host/README.md view/README.md; do
  mkdir -p "$DIR/docs/kit/$(dirname "$f")"
  cp "$REPO/kit/$f" "$DIR/docs/kit/$f"
done
cp "$REPO"/kit/docs/*.md "$DIR/docs/kit/docs/"
# kit/API.md's Views section also names the view contract draft; test/setup.test.js holds this list to its links
cp "$REPO/project/2026-11-25-package-format-draft.md" "$REPO/project/2026-11-27-controls-draft.md" "$REPO/project/2026-11-29-view-contract-draft.md" "$DIR/docs/project/"
cp "$CT/docs/rules.md" "$DIR/rules.md"
cp "$CT/docs/task.md" "$DIR/task.md"
cp "$CT/data/checks.json" "$DIR/checks.json"
cp -R "$CT/lens/lensbench" "$DIR/lensbench"
cat > "$DIR/check.sh" <<EOF
#!/bin/sh
# Checks your folder (lensbench/, your package folder, checks/ and workbench.js); exits 1 on a violation. Takes no argument.
CAMERA_TRIAL_LOG=$DIR/log.jsonl exec node $CT/check.js $DIR
EOF
cat > "$DIR/hash.sh" <<EOF
#!/bin/sh
# Rewrites a package folder's wb-package.json "files" with every file's hash: ./hash.sh <folder>
exec node $REPO/scripts/pkg/hash.js "\$@"
EOF
chmod 755 "$DIR/check.sh" "$DIR/hash.sh"
if [ "${CAMERA_SETUP_ONLY:-0}" = 1 ]; then echo "$DIR"; exit 0; fi
BRIEF=$(sed -n '/^---$/,$p' "$CT/brief.md" | sed '1d' | sed "s#<DIR>#$DIR#g")
cd "$DIR"
date +%s > "$DIR/wall.txt"
status=0
claude -p "$BRIEF" --model "$MODEL" --output-format stream-json --verbose \
  --permission-mode acceptEdits --allowedTools "Bash Read Write Edit Glob Grep" \
  --disallowedTools "WebSearch WebFetch Agent" --strict-mcp-config --no-session-persistence \
  --max-budget-usd "${CAMERA_BUDGET:-15}" \
  > "$DIR/transcript.jsonl" 2> "$DIR/stderr.txt" || status=$?
date +%s >> "$DIR/wall.txt"
exit $status
