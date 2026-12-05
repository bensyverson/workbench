#!/usr/bin/env bash
# Round 8's check for the optics task: `wb bench check` on every .bench file in the leg's folder, then the
# run checks (check-r8-run.mjs: the small functions against the JavaScript original, the tracer against the ports' goldens).
# Prints the diagnostics as the checker words them. Exit 0 when nothing is found, 1 on any finding, 2 on usage.
# Usage: check-r8.sh <leg folder>      (the folder holds optics.bench)
# Uses $WB if set, else target/release/wb, built with `cargo build -p wb-cli --release` when missing.
set -u
out="${1:?usage: check-r8.sh <leg folder>}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
wb="${WB:-$root/target/release/wb}"
if [ ! -x "$wb" ]; then
  echo "building wb (cargo build -p wb-cli --release) ..."
  (cd "$root" && cargo build -p wb-cli --release -q) || { echo "the build of wb failed"; exit 2; }
fi
shopt -s nullglob
files=("$out"/*.bench)
if [ ${#files[@]} -eq 0 ]; then echo "no .bench files in $out"; exit 1; fi
if [ ! -f "$out/optics.bench" ]; then echo "$out/optics.bench is missing: the task's file must be named optics.bench"; exit 1; fi
status=0
for f in "${files[@]}"; do
  echo "== wb bench check $f"
  "$wb" bench check "$f" || status=1
done
if [ $status -ne 0 ]; then
  echo "== run checks skipped: fix the checker's findings first"
  exit 1
fi
echo "== run checks on $out/optics.bench"
node "$here/check-r8-run.mjs" "$wb" "$out/optics.bench" || status=1
exit $status
