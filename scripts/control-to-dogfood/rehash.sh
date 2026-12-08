#!/usr/bin/env bash
# Refills the wb-package.json hashes of the fixture packages after an edit (the checker refuses a stale
# manifest with K006). Run it after editing any kits/*/packages/*/*.bench; it changes only the manifests.
# Usage: rehash.sh      Uses $WB if set, else target/release/wb.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
wb="${WB:-$root/target/release/wb}"
for pkg in "$here"/kits/*/packages/*/; do
  "$wb" package hash "$pkg"
done
