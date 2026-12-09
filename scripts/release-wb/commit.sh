#!/usr/bin/env bash
# Prints the commit a release stage or asset folder is built from: HEAD's sha, or `<sha>+dirty` when the checkout has
# uncommitted or untracked changes (git status --porcelain), or `unknown` outside a git checkout. assemble.sh and
# build-all.sh write it to COMMIT; publish.sh refuses a `+dirty` one, since a binary built from a dirty tree is not the
# commit that gets tagged.
# Usage: commit.sh <checkout>
set -u
repo="${1:?usage: commit.sh <checkout>}"
sha="$(git -C "$repo" rev-parse HEAD 2>/dev/null)" || { echo unknown; exit 0; }
if [ -n "$(git -C "$repo" status --porcelain 2>/dev/null)" ]; then echo "$sha+dirty"; else echo "$sha"; fi
