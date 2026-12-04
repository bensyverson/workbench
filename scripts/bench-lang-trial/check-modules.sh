#!/usr/bin/env bash
# Checks a module leg's output folder for what can be checked without a parser:
# the edition line, leftovers of the JavaScript Definition API, type names in strings,
# and a quoted first argument to a chain step in a Program. Prints the GUESS and STRAIN counts.
# Usage: check-modules.sh <out folder>. Exit 1 when something is flagged.
set -u
out="${1:?usage: check-modules.sh <out folder>}"
status=0
# flag <file> <pattern> <why>: prints each matching line; succeeds when there was one.
flag() {
  local hits
  hits=$(grep -n -E "$2" "$1") || return 1
  printf '%s\n' "$hits" | sed "s|^|$1:|; s|\$|   <- $3|"
}
shopt -s nullglob
files=("$out"/*.bench)
if [ ${#files[@]} -eq 0 ]; then echo "no .bench files in $out"; exit 1; fi
for f in "${files[@]}"; do
  first=$(head -n 1 "$f")
  if [ "$first" != "bench 1" ]; then echo "$f:1: the first line must be 'bench 1'"; status=1; fi
  flag "$f" 'defineDialect|defineGrammar|defineRuntime|defineUI|ctx\.(error|warn|files|params|inputs)|kernels|\$\.' "the JavaScript Definition API" && status=1
  flag "$f" '"(f64|f32|int|bool|str|String|void)"|struct\(|listOf\(|enumOf\(' "a type written as a string or a JS shape" && status=1
  flag "$f" '^\s*\.[a-zA-Z_]+\("' "a quoted first argument to a step: a name or a text? (fine for text a person reads)"
done
echo "GUESS: $(cat "${files[@]}" | grep -c 'GUESS:')  STRAIN: $(cat "${files[@]}" | grep -c 'STRAIN:')"
exit $status
