#!/bin/zsh
# Interleaved rounds of one workload compiled under each experiment setting, with `uptime` per
# round, on a runner built with rc-experiment.patch applied (README.md).
#
#   zsh scripts/lir-counts/rounds.sh peg <peg dir> <bits>...    (variants.mjs's dir: 20 to 400 statements)
#   zsh scripts/lir-counts/rounds.sh fm - <bits>...             (fm.bench voice, 0.01 s to 2 s at 44.1 kHz)
here=${0:A:h}
root=${here:h:h}
runner=$root/target/interp-speed-exp/wasm32-unknown-unknown/release/interp_speed_wasm_runner.wasm
workload=$1
dir=$2
shift 2
for round in 1 2 3 4; do
  uptime
  for e in "$@"; do
    if [[ $workload == peg ]]; then
      RUNNER=$runner EXP=$e node $here/time-exp.mjs $dir/peg-base.bench pegWork @$dir/args-20.json @$dir/args-400.json 20 400 --samples 7
    else
      RUNNER=$runner EXP=$e node $here/time-exp.mjs $root/scripts/interp-speed/fm.bench voice '[220.0, 0.01, 44100.0]' '[220.0, 2.0, 44100.0]' 441 88200 --samples 7
    fi
  done
done
uptime
