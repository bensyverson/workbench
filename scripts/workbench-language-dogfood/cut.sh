#!/bin/sh
# Writes draft-api.md: "The draft API" of project/2026-11-29-workbench-dialect-draft.md, up to "What to report", without
# the italic lead-in or the block quotes (the record's correction notes). The opening text is this packet's own.
# Usage: scripts/workbench-language-dogfood/cut.sh        (rewrites draft-api.md here; rerun when the draft changes)
set -eu
HERE=$(cd "$(dirname "$0")" && pwd -P)
REPO=$(cd "$HERE/../.." && pwd -P)
{
  cat <<'EOF'
# A draft addition to the kit

`kit/workbench` is not built: the file this page describes, the page tree and `hits` cannot be run yet. What it says of a package's own declarations (ports, frames, Controls, a runtime, `ctx.programs`, `ctx.warn`) is the kit as the pages under `docs/` teach it, except where it names `hits`. Words in angle brackets are yours to choose, as in those pages.

EOF
  awk '
    /^## The draft API$/ { on = 1; next }
    on && /^### What to report$/ { exit }
    on && /^\*This section is what a blind agent is given/ { next }
    on && /^>/ { next }
    on { print }
  ' "$REPO/project/2026-11-29-workbench-dialect-draft.md" | cat -s | sed '1{/^$/d;}'
} > "$HERE/draft-api.md"
echo "$HERE/draft-api.md"
