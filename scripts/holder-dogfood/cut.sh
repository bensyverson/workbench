#!/bin/sh
# Writes draft-api.md: "The draft API" of three drafts in project/, each cut from that heading to "What to report".
# Usage: scripts/holder-dogfood/cut.sh        (rewrites scripts/holder-dogfood/draft-api.md; rerun when a draft changes)
# The stage 2 section also stops before "A call for a named shape": the call form is parked (Ben, 2026-11-29).
# The text between the parts is this packet's own, not a draft's: the README says where each line of it comes from.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd -P)
REPO=$(cd "$HERE/../.." && pwd -P)
# section <file>: the lines after "## The draft API", without its italic lead-in, up to the first stop heading
section() {
  awk '
    /^## The draft API$/ { on = 1; next }
    on && /^### (What to report|A call for a named shape)$/ { exit }
    on && /^\*This section is what a blind agent is given/ { next }
    on { print }
  ' "$1"
}
{
  cat <<'EOF'
# A draft addition to the kit

None of this is built. Words in angle brackets are yours to choose, as in the kit's pages. Part 1 lets an argument be a nested value. Part 2 lets an argument be another language's Program, or a handle of one. Part 3 lets a language's ports follow its Program, and lets a language say what of its Program another language's check may read. `program` and `handle` are imported from `"kit/define"` beside `name`, `ref` and `data`.

Part 3 adds to part 2. Where they differ, part 3 wins.

# Part 1: shapes that hold themselves

EOF
  section "$REPO/project/2026-11-29-recursive-shape-draft.md"
  printf '# Part 2: Programs and handles as arguments\n\n'
  section "$REPO/project/2026-11-29-programs-and-handles-as-values-draft.md"
  printf '# Part 3: ports that follow the Program, and what a held Program publishes\n\n'
  section "$REPO/project/2026-11-29-holder-outputs-draft.md"
} > "$HERE/draft-api.md"
echo "$HERE/draft-api.md"
