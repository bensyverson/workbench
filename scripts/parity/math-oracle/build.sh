#!/bin/sh
# Builds the oracle with the system clang, no fused multiply-add:
#   scripts/parity/math-oracle/build.sh <output-binary>
set -e
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh <output-binary>}
clang++ -std=c++20 -O2 -ffp-contract=off -fno-fast-math -fno-builtin \
  -I"$here/shim" -I"$here/shim/src/base" -I"$here" \
  "$here/ieee754.cc" "$here/oracle.cc" -o "$out"
