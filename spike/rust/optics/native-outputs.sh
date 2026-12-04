#!/bin/sh
# Runs the native binary over each job node wrote (compare.mjs writes out/job-*.bin) and keeps its outputs for the comparison.
# usage: native-outputs.sh [hypot-mode]
cd "$(dirname "$0")" || exit 1
mode="${1:-0}"
for job in out/job-*.bin; do
  label="${job#out/job-}"
  label="${label%.bin}"
  ./target/release/native "$job" 3 "out/native-$label-$mode.bin" "$mode"
done
