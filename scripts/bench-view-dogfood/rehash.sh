#!/usr/bin/env bash
# Refills the wb-package.json hashes of every fixture package and of the kit's own `view` package
# (kit/bench/packages/view) after an edit (they are `wb package` folders, and the checker refuses a
# stale one with K006). Run it after editing any kits/*/packages/*/*.bench or kit/bench/packages/view;
# it changes only the manifests. setup.sh copies `view` with the manifest this writes.
# Usage: rehash.sh      Uses $WB if set, else target/release/wb.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
wb="${WB:-$root/target/release/wb}"
for pkg in "$here"/kits/*/packages/*/ "$root/kit/bench/packages/view/"; do
  "$wb" package hash "$pkg"
done
