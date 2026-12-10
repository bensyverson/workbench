# esp32-spike: bench-c units on an ESP32-C3 under QEMU

A disposable spike (leaf `q2apLE`; [the findings](../../project/2026-12-10-esp32-c3-spike-findings.md)). It takes a sample of bench-ir's corpus (the programs bench-c's `tests/it/corpus.rs` emits), writes each as a bench-c unit wrapped in bench-c's own test host (`crates/bench-c/tests/it/harness.rs`, included as it is), links them all into one ESP-IDF app for the ESP32-C3, runs it under Espressif's QEMU, and holds every run to the LIR interpreter: how it ended, the values, the trap record, the counts, the live blocks, and the memory hash. The same units also run natively, for the time ratio. Like `scripts/c-spike/`, it is **not a workspace member** (its own `[workspace]` and a copy of the root `Cargo.lock`): the gate never builds it, and nothing here is in `npm test` or `cargo test`.

## Install (once, outside the repository)

ESP-IDF v6.1.1 and Espressif's QEMU under `~/esp` (4.2 GB: `du -sh ~/esp`, 2.7 GB of it the riscv32 toolchain and 439 MB the downloaded archives in `~/esp/.espressif/dist`, which may be deleted):

```sh
mkdir -p ~/esp/bin && ln -s /opt/homebrew/bin/python3.12 ~/esp/bin/python3     # see Traps: Python 3.15
git clone -b v6.1.1 --depth 1 --recursive --shallow-submodules https://github.com/espressif/esp-idf.git ~/esp/esp-idf
cd ~/esp/esp-idf && IDF_TOOLS_PATH=~/esp/.espressif PATH=~/esp/bin:$PATH ./install.sh esp32c3
```

QEMU (`esp-develop-9.2.2-20260417`, the release ESP-IDF 6.1 pins) links Homebrew's `libgcrypt` and `sdl2`. To keep everything under `~/esp` rather than `brew install` them: extract the release tarball to `~/esp/qemu-riscv32`, `brew fetch` the bottles of `libgcrypt`, `libgpg-error`, `sdl2-compat` and `sdl3` (no install), copy their dylibs and Homebrew's `libintl.8.dylib` into `~/esp/lib` (`libSDL3.0.dylib` as `libSDL3.dylib`), point the binary and the libraries at them with `install_name_tool -change`, and re-sign each with `codesign -f -s -`. With the dependencies installed by Homebrew instead, `idf_tools.py install qemu-riscv32` works as documented.

## Run

```sh
scripts/esp32-spike/run.sh <work dir> [emit native esp qemu sizes compare]   # all stages by default
```

| Stage | Does | Writes (under the work dir) |
|---|---|---|
| `emit` | builds the tool (`cargo build --release --offline`), picks the sample, writes each unit and the interpreter's run of it | `units/u<k>.c`, `units/bench_math.[ch]`, `units/units.def`, `want<k>.txt`, `programs.tsv`, `esp/` (a copy of `esp/` here with the units) |
| `native` | clang `-std=c11 -O2 -ffp-contract=off`, `native/native.c` as host: each unit once, `fbench.c`, then each unit 200 times for its fastest entry call | `native.log`, `native-time.log` |
| `esp` | `idf.py build` (gcc `-O2`: `CONFIG_COMPILER_OPTIMIZATION_PERF`), then a 4 MB flash image | `esp/build/`, `build.log`, `flash.bin` |
| `qemu` | `qemu-system-riscv32 -machine esp32c3 -icount shift=0 -no-reboot`, until the app prints `=== spike done` or the chip halts | `esp.log` |
| `sizes` | each unit's object: `riscv32-esp-elf-size` of the ESP build's, `size` of an arm64 `-O2` build | `sizes.tsv` |
| `compare` | `esp32-spike compare` of both logs against `want<k>.txt` | stdout |

Knobs: `STRIDE` (default 16: every 16th emitting program, plus every one that calls bench-math, every fifth that holds an f32, and the heavy ones `run.sh` names), `CAP` (default 147456: a unit whose run needs more memory runs under this limit and is held to the interpreter's run under the same limit), `ESP_ROOT` (default `~/esp`), `QEMU`. The tool alone: `esp32-spike list` (every emitting program with its tags and counts), `esp32-spike emit <dir> <stride> <cap> [name...]`, `esp32-spike compare <dir> <log>`.

## What it measures

- **Parity:** per unit, `agree` (end, values with every NaN one NaN, trap record, steps/cells/peak depth, live blocks and copies) and `mem-exact` (also the value bits, the memory in use, its hash and the result bytes). Prove it can fail: edit a `want<k>.txt` and rerun `compare`.
- **Memory:** `min_limit` in `programs.tsv` is the smallest `mem_limit` under which the interpreter's run is its run under 64 MB (bisected), the linear memory the run needs.
- **Stack:** `stack_call` is the task's stack high-water mark right after the entry call (FreeRTOS paints the stack), `stack_before` the same just before it; `stack_peak` includes the host's printing. Bytes, in a 32 KB task.
- **Time:** on the C3, `cycles` of the entry call from `esp_cpu_get_cycle_count()`. Under `-icount shift=0` QEMU retires one instruction per virtual nanosecond and the counter runs at 160 MHz of that virtual time, so **instructions = cycles x 6.25** (calibrated each run by `=== calibrate`: a 300,000-instruction loop reads 48,008 cycles). That is an instruction count, not silicon time: the real C3 takes more than one cycle for a load, a taken branch or a multiply. Natively, `ns_min` is the fastest of 200 entry calls (`mach_absolute_time`, about 42 ns a tick).
- **Arithmetic:** `fbench` rows: N dependent operations of each kind, in the same ticks (C3 cycles; native ns).

## Traps

- **`idf.py` says the Python environment `idf6.1_py3.15_env` is not found** → ESP-IDF picks the first `python3` on `PATH`; put `~/esp/bin` (a `python3` link to 3.12) first, as `run.sh` does. (confirmed 2026-12-10)
- **`qemu-system-riscv32 --version` hangs with no output** → sdl2-compat is showing a modal dialog on the desktop because it cannot find SDL3; put `libSDL3.dylib` beside `libSDL2-2.0.0.dylib`, and kill the stuck process by pid. (confirmed 2026-12-10)
- **`DYLD_LIBRARY_PATH` is ignored when QEMU runs under `timeout`** → macOS strips `DYLD_*` through protected binaries; rewrite the install names with `install_name_tool` instead. (confirmed 2026-12-10)
- **The ESP build fails on `format '%u' expects ... 'u32' {aka 'long unsigned int'}`** → riscv32-esp-elf-gcc's `uint32_t` is `unsigned long`; bench-c's test host prints a u32 with `%u` (and loops `i < 0u` when an entry returns no bytes, `-Wtype-limits`). `esp/main/CMakeLists.txt` keeps both warnings. (confirmed 2026-12-10)
- **gcc `-O2` fails bench_math.c on `'fq' may be used uninitialized`** → a false positive in `__kernel_rem_pio2` under ESP-IDF's `-Werror`; kept a warning for that file. (confirmed 2026-12-10)
- **A unit panics with a store access fault at a small address** → the host's `calloc` of `mem_limit` returned NULL (bench-c's test host does not check); lower `CAP` below the `largest_block` the log prints. (confirmed 2026-12-10)
