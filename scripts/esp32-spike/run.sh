#!/usr/bin/env bash
# Emits the sample, runs it natively and on an ESP32-C3 under Espressif's QEMU, and compares both with the
# LIR interpreter. Usage: scripts/esp32-spike/run.sh <work dir> [stage...]; stages: emit native esp qemu
# sizes compare (all by default). README.md says what each measures.
set -euo pipefail

WORK=${1:?usage: run.sh <work dir> [stage...]}
shift
STAGES=${*:-emit native esp qemu sizes compare}
HERE=$(cd "$(dirname "$0")" && pwd)
ESP_ROOT=${ESP_ROOT:-$HOME/esp}
QEMU=${QEMU:-$ESP_ROOT/qemu-riscv32/qemu/bin/qemu-system-riscv32}
STRIDE=${STRIDE:-16}
CAP=${CAP:-147456}
# heavier programs the stride misses: loops to the step budget, deep recursion, a cell-budget doubling
EXTRA=(files::L46 budget::L77 budget::L26 files::L40 files::L52 flow::recursion_is_allowed
  flow::mutual_recursion_in_any_order engine::L85 review47_probes::L98
  strings::doubling_a_string_hits_the_cell_budget lists::list_fn_count_map_filter_flatmap_reduce)
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$WORK/target}
TOOL=$CARGO_TARGET_DIR/release/esp32-spike

has() { [[ " $STAGES " == *" $1 "* ]]; }
mkdir -p "$WORK"

if has emit; then
  cargo build --release --offline --manifest-path "$HERE/Cargo.toml"
  rm -rf "$WORK/units" "$WORK/esp"
  "$TOOL" emit "$WORK" "$STRIDE" "$CAP" "${EXTRA[@]}"
  cp -R "$HERE/esp" "$WORK/esp"
  cp -R "$WORK/units" "$WORK/esp/main/units"
fi

if has native; then
  clang -std=c11 -O2 -ffp-contract=off -Wall -Wextra -I "$HERE/esp/main" -I "$WORK/units" \
    -o "$WORK/native" "$WORK"/units/u*.c "$WORK/units/bench_math.c" "$HERE/esp/main/fbench.c" "$HERE/native/native.c" -lm
  "$WORK/native" > "$WORK/native.log" 2> "$WORK/native-time.log"
fi

if has esp; then
  # export.sh prints its own banner; idf.py needs the environment it sets
  export IDF_TOOLS_PATH=${IDF_TOOLS_PATH:-$ESP_ROOT/.espressif}
  # the python the install used (README.md Traps: ESP-IDF 6.1 with Python 3.15)
  export PATH=$ESP_ROOT/bin:$PATH
  # shellcheck disable=SC1091
  . "$ESP_ROOT/esp-idf/export.sh" > "$WORK/export.log"
  idf.py -C "$WORK/esp" -B "$WORK/esp/build" build > "$WORK/build.log" 2>&1 || { tail -40 "$WORK/build.log"; exit 1; }
  (cd "$WORK/esp/build" && esptool.py --chip esp32c3 merge-bin --fill-flash-size 4MB -o "$WORK/flash.bin" @flash_args) > "$WORK/merge.log" 2>&1
fi

if has qemu; then
  # -icount shift=0: one guest instruction per virtual nanosecond, so the clocks count instructions
  # (README.md: what that is and is not). The app resets when it is done, which -no-reboot turns into an exit.
  "$QEMU" -nographic -no-reboot -machine esp32c3 -icount shift=0 \
    -drive "file=$WORK/flash.bin,if=mtd,format=raw" > "$WORK/esp.log" 2>&1 &
  QPID=$!
  for _ in $(seq 1 600); do
    grep -qE "=== spike done|CPU halted" "$WORK/esp.log" 2>/dev/null && break
    kill -0 "$QPID" 2>/dev/null || break
    sleep 1
  done
  sleep 1
  kill "$QPID" 2>/dev/null || true
  wait "$QPID" 2>/dev/null || true
  grep -q "=== spike done" "$WORK/esp.log" || { echo "QEMU did not finish: $WORK/esp.log"; tail -30 "$WORK/esp.log"; }
fi

if has sizes; then
  # code and constant bytes of each unit's object: riscv32 from the ESP build, arm64 compiled here alike
  RVSIZE=$(ls "$ESP_ROOT"/.espressif/tools/riscv32-esp-elf/*/riscv32-esp-elf/bin/riscv32-esp-elf-size | head -1)
  OBJ="$WORK/esp/build/esp-idf/main/CMakeFiles/__idf_main.dir/units"
  mkdir -p "$WORK/obj"
  printf 'k\trv32_text\trv32_data\trv32_bss\tarm64_text\tarm64_data\n' > "$WORK/sizes.tsv"
  for src in "$WORK"/units/u*.c; do
    k=$(basename "$src" .c); k=${k#u}
    clang -std=c11 -O2 -ffp-contract=off -I "$HERE/esp/main" -I "$WORK/units" -c -o "$WORK/obj/u$k.o" "$src"
    rv=$("$RVSIZE" "$OBJ/u$k.c.obj" | tail -1 | awk '{print $1"\t"$2"\t"$3}')
    arm=$(size "$WORK/obj/u$k.o" | tail -1 | awk '{print $1"\t"$2}')
    printf '%s\t%s\t%s\n' "$k" "$rv" "$arm" >> "$WORK/sizes.tsv"
  done
  "$RVSIZE" "$OBJ/bench_math.c.obj" | tail -1 | awk '{print "bench_math rv32 text "$1" data "$2}'
  "$RVSIZE" "$WORK/esp/build/bench_spike.elf" | tail -1 | awk '{print "app rv32 text "$1" data "$2" bss "$3}'
fi

if has compare; then
  echo "--- native (clang -O2, this machine) against the interpreter"
  "$TOOL" compare "$WORK" "$WORK/native.log" | tail -1
  echo "--- ESP32-C3 (QEMU, gcc -O2) against the interpreter"
  "$TOOL" compare "$WORK" "$WORK/esp.log"
fi
