#!/bin/zsh
# Interleaved rounds of source variants of one workload, compiled on the interp-speed runner, with
# `uptime` per round, so the variants share the machine's load (leaf zLuoKO). See README.md.
#
#   zsh scripts/peg-profile/interleave.sh [--no-liftoff] <rounds> <fn> <args small> <args large> <units small> <units large> <file.bench>...
#
# --no-liftoff runs node with V8's baseline wasm compiler off, so every function (the core's and the
# generated module's) is optimized before it first runs: the first call pays about 2.5 s, and the
# samples after it spread a few percent instead of 30% (README.md, Traps).
here=${0:A:h}
root=${here:h:h}
node_flags=()
if [[ $1 == --no-liftoff ]]; then
  node_flags=(--no-liftoff)
  shift
fi
rounds=$1
fn=$2
small=$3
large=$4
us=$5
ul=$6
shift 6
for round in $(seq 1 $rounds); do
  uptime
  for f in "$@"; do
    node $node_flags $root/scripts/lir-counts/time-exp.mjs $f $fn $small $large $us $ul --samples 7
  done
done
uptime
