#!/bin/zsh
# The recorded run of README.md: every variant compiled at 20 and 400 statements, then the bridge's
# micro-benchmarks, with uptime before and after. Needs the interp-speed wasm runner (its README).
#   zsh scripts/peg-profile/run.sh <out dir> [samples]
here=${0:A:h}
out=$1
samples=${2:-3}
node $here/variants.mjs $out
uptime
for v in base A B C D AB AC ABC ABD; do
  node $here/time-variant.mjs $out/peg-$v.bench pegWork @$out/args-20.json @$out/args-400.json 20 400 --samples $samples --depth 100
done
node $here/time-variant.mjs $here/micro.bench native '[1000]' '[1000000]' 1000 1000000 --samples 5
node $here/time-variant.mjs $here/micro.bench bridged '[1000]' '[200000]' 1000 200000 --samples 5
node $here/time-variant.mjs $here/micro.bench bridgedDyn '["_ab", "b", 1000]' '["_ab", "b", 200000]' 1000 200000 --samples 5
node $here/time-variant.mjs $here/micro.bench sliceBig '[10, 1000]' '[10, 100000]' 1000 100000 --samples 5
node $here/time-variant.mjs $here/micro.bench sliceBig '[1000, 1000]' '[1000, 20000]' 1000 20000 --samples 5
node $here/time-variant.mjs $here/micro.bench sliceBig '[10000, 1000]' '[10000, 5000]' 1000 5000 --samples 5
uptime
