#!/usr/bin/env bash
# Refills every fixture package's wb-package.json hashes after an edit (the kit packages are
# `wb package` folders, and the checker refuses a stale one with K006). Run it after editing any
# kits/*/packages/*/*.bench; it changes only the manifests. The kit's own `view` package is copied
# by setup.sh and not hashed here.
# Usage: rehash.sh      Uses $WB if set, else target/release/wb.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
wb="${WB:-$root/target/release/wb}"
for pkg in "$here"/kits/*/packages/*/; do
  "$wb" package hash "$pkg"
done
