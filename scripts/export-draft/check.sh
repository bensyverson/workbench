#!/bin/sh
# Checks the draft headers of the C export (README.md, "What check.sh checks"). Exit 0 when all hold.
# $CC picks the compiler (default cc).
set -u
here=$(cd "$(dirname "$0")" && pwd)
cc=${CC:-cc}
flags="-std=c11 -Wall -Wextra -Werror -pedantic"
out=$(mktemp -d "${TMPDIR:-/tmp}/export-draft.XXXXXX")
trap 'rm -rf "$out"' EXIT
fail=0

for p in wb_cli csv habits photo town stage b; do
  # 1. the header alone, with the main that uses it, syntax only
  if ! $cc $flags -fsyntax-only "$here/use/${p}_use.c"; then
    echo "FAIL $p.h: does not compile (-fsyntax-only)"; fail=1; continue
  fi
  # 2. built with its stub and run: every function the header declares is named in the output
  if ! $cc $flags "$here/stub/${p}_stub.c" "$here/use/${p}_use.c" -o "$out/$p"; then
    echo "FAIL $p.h: stub and main do not build"; fail=1; continue
  fi
  if ! "$out/$p" > "$out/$p.txt"; then
    echo "FAIL $p.h: the main exited nonzero"; fail=1; continue
  fi
  missing=""
  for f in $(sed -n 's/^[a-zA-Z_][a-zA-Z0-9_ *]*[ *]\([a-z][a-zA-Z0-9_]*\)(.*/\1/p' "$here/$p.h"); do
    grep -qw "$f" "$out/$p.txt" || missing="$missing $f"
  done
  n=$(sed -n 's/^[a-zA-Z_][a-zA-Z0-9_ *]*[ *]\([a-z][a-zA-Z0-9_]*\)(.*/\1/p' "$here/$p.h" | wc -l | tr -d ' ')
  if [ -n "$missing" ]; then
    echo "FAIL $p.h: not used:$missing"; fail=1
  else
    echo "ok   $p.h: $n functions, each called and read back"
  fi
done

# 3. the hand-written CSV tool, against csv.h and wb_cli.h, with no cast and no offset arithmetic
if $cc $flags -fsyntax-only "$here/reference/csvx.c"; then
  types='char|short|int|long|float|double|void|bool|u?int[0-9]+_t|size_t|u?intptr_t|csv_[A-Za-z_]+|wb_[A-Za-z_]+'
  if grep -nE "\\((const )?(unsigned |signed )?($types)( ?\\*)*\\)|at_" "$here/reference/csvx.c" > "$out/casts.txt"; then
    echo "FAIL reference/csvx.c: a cast or a handle's member:"; cat "$out/casts.txt"; fail=1
  else
    echo "ok   reference/csvx.c: compiles, no cast, no handle member"
  fi
else
  echo "FAIL reference/csvx.c: does not compile"; fail=1
fi
exit $fail
