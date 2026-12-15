#!/usr/bin/env bash
# Steps, cells and wall time of text's find and contains on a 1 MB text (README.md).
# Usage: measure.sh <wb> [code points, default 1000000]
set -eu
wb="${1:?usage: measure.sh <wb> [code points]}"
n="${2:-1000000}"
here="$(cd "$(dirname "$0")" && pwd)"
big=(--steps 1000000000 --cells 1000000000 --stats)

run() { # run <engine> <function> <args-json>
  local start end out
  start="$(perl -MTime::HiRes=time -e 'print time')"
  out="$("$wb" bench run "$here/measure.bench" "$2" "$3" --engine "$1" "${big[@]}" 2>&1)" || true
  end="$(perl -MTime::HiRes=time -e 'print time')"
  printf '%s %s %s\n  wall %s s\n' "$1" "$2" "$3" "$(perl -e "printf '%.3f', $end - $start")"
  printf '%s\n' "$out" | sed 's/^/  /'
}

# The same size in bytes: <n> ASCII code points, and half as many Greek ones (two bytes each).
for pair in "abcdefghij:$n" "ΑΒΓΔΕΖΗΘΙΚ:$((n / 2))"; do
  unit="${pair%:*}"
  count="${pair##*:}"
  for engine in tree wasm c; do
    run "$engine" base "[$count, \"$unit\", \"Needle\"]"
    for fn in caselessFind caselessContains exactIndexOf; do
      run "$engine" "$fn" "[$count, \"$unit\", \"Needle\", \"Needle\"]"
    done
  done
  # The default budgets (no --steps or --cells): what a Program gets on the page and in wb run.
  for fn in caselessFind caselessContains exactIndexOf; do
    printf 'default budgets %s %s %s\n' "$fn" "$count" "$unit"
    "$wb" bench run "$here/measure.bench" "$fn" "[$count, \"$unit\", \"Needle\", \"Needle\"]" --stats 2>&1 | sed 's/^/  /' || true
  done
done
