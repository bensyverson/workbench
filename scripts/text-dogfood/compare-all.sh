#!/usr/bin/env bash
# Every case of the 2026-12-14 run, one comparison a program (README.md).
# Usage: compare-all.sh <trial dir> <wb> <work dir>
set -eu
usage="usage: compare-all.sh <trial dir> <wb> <work dir>"
trial="${1:?$usage}"
wb="${2:?$usage}"
work="${3:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
in="$work/inputs"
node "$here/gen-inputs.js" "$in"
failed=0

compare() { # compare <leg> <case> ...
  local leg="$1"
  shift
  echo "== $leg"
  node "$here/compare.js" "$leg" --leg-dir "$trial/$leg" --wb "$wb" --work "$work" "$@" || failed=1
}

notes=()
for q in 'straße' 'STRASSE' 'οδοσ' 'σοφια' 'istanbul' 'k' 'über' 'zzz'; do notes+=("$in/notes.txt::$q"); done
notes+=("$in/empty.txt::haus" "$in/crlf.txt::haus" "$in/crlf.txt::ΟΔΟς")
compare notes-haiku "${notes[@]}" "$in/notes.txt::S"
compare notes-sonnet "${notes[@]}" "$in/notes.txt::"

haiku=()
for q in '' 'timeout' 'refused' 'straße' 'σοφια' 'istanbul' 'k sign' '300 k' 'İstanbul' 'ΟΔΟς' 'user=\d+' 'timed? out|refused' 'a(b' 'S'; do haiku+=("$in/log.txt::$q"); done
compare logs-haiku "${haiku[@]}" "$in/log-crlf-bad.txt::USER" "$in/empty.txt::x" "$in/log6k.txt::timeout"

sonnet=()
for q in 'w:' 'w:timeout' 'w:REFUSED user' 'w:straße' 'w:σοφια' 'w:istanbul' 'w:300 k' 'p:user=\d+' 'p:timed? out|refused' 'P:timed? out|refused' 'p:ΟΔΟς' 'p:a(b' 'w:S'; do sonnet+=("$in/log.txt::$q"); done
compare logs-sonnet "${sonnet[@]}" "$in/log-crlf-bad.txt::w:user" "$in/empty.txt::w:" "$in/log6k.txt::w:timeout" "$in/log6k.txt::p:user=\d+"

exit "$failed"
