#!/usr/bin/env bash
# Builds the release `wb`: the wasm core first, then the binary, always in that order, so the binary embeds a core built
# from the sources it ships with. (wb-cli's build script also refuses a release build whose core carries another source
# stamp, so a skipped first step fails loudly instead of shipping a stale core.)
# Usage: build.sh        Prints the path of the binary on success.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
cd "$repo"
cargo build --release --target wasm32-unknown-unknown -p wb-wasm
cargo build --release -p wb-cli
echo "$repo/target/release/wb"
