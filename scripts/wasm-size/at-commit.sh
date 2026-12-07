#!/bin/sh
# Builds the page core at a commit in a scratch worktree and prints its gzipped size.
# Usage: scripts/wasm-size/at-commit.sh <commit> <scratch-worktree> <out-dir>
# Keeps the wasm as <out-dir>/<commit>.wasm for `wasm-size.mjs --diff`.
set -e
commit="$1"; wt="$2"; out="$3"
git -C "$wt" checkout --detach --quiet "$commit"
# The release profile strips names from 2026-12-07 on; this build keeps them for the attribution.
(cd "$wt" && cargo build --release --target wasm32-unknown-unknown -p wb-wasm --config 'profile.release.strip="debuginfo"' 2>&1 | tail -1)
mkdir -p "$out"
cp "$wt/target/wasm32-unknown-unknown/release/wb_wasm.wasm" "$out/$commit.wasm"
printf '%s %s\n' "$commit" "$(gzip -9 -c "$out/$commit.wasm" | wc -c | tr -d ' ')"
