#!/bin/zsh
# Interleaved rounds of source variants of one workload, compiled on the interp-speed runner, with
# `uptime` per round, so the variants share the machine's load (leaf zLuoKO). See README.md.
#
#   zsh scripts/peg-profile/interleave.sh [--liftoff] <rounds> <fn> <args small> <args large> <units small> <units large> <file.bench>...
#
# Each timing runs under node --no-liftoff, V8's steady state (time-exp.mjs does it; the first call
# pays about 2.5 s, and the samples after it spread a few percent instead of 30%). --liftoff keeps
# V8's own tiering, which is the old behavior (README.md, Traps).
here=${0:A:h}
root=${here:h:h}
tool_flags=()
if [[ $1 == --liftoff ]]; then
  tool_flags=(--liftoff)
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
    node $root/scripts/lir-counts/time-exp.mjs $f $fn $small $large $us $ul --samples 7 $tool_flags
  done
done
uptime
