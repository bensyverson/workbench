# bench-c on an ESP32-C3 under QEMU: spike findings

*2026-12-10, leaf `q2apLE` (stage 5, [the target profiles design](2026-12-10-target-profiles-design.md)). The tool: [`scripts/esp32-spike/`](../scripts/esp32-spike/README.md).*

## The answer

**Yes.** bench-c's emitted C, its runtime and `bench_math.c` build under ESP-IDF v6.1.1 for the ESP32-C3 (riscv32-esp-elf-gcc 15.2.0, picolibc, `-O2`) **with no change to the emitted code or the runtime**, and all 39 sampled corpus programs run under Espressif's QEMU exactly as the LIR interpreter runs them: the same end, values, trap record, steps, cells and peak depth, live blocks and copies, and **a bit-identical memory hash** (39/39 `mem-exact`; native clang `-O2` on the M5 Pro gives the same 39/39). The one build change is outside the emitted code's meaning: gcc's `-Wmaybe-uninitialized` fires once in `bench_math.c` (`fq` in `__kernel_rem_pio2`), which ESP-IDF's `-Werror` turns into a failure; the spike demotes it to a warning for that file.

The binding constraint is **memory, not portability**: the region's 64 KB minimum chunk (`bench_lir::region::MIN_CHUNK`) makes every run need at least 65,760 bytes of linear memory and any program that allocates at least 131,296, while the app's largest free heap block is 188,416 bytes (155,648 once a unit's 32 KB task stack exists). Five of the 39 programs, which reach a cell or step budget on the desktop after 0.6 to 33 MB, end on the C3 in the interpreter's own internal error, "the region is out of memory", under a 144 KB limit. Soft float costs 70 to 900 instructions an operation, and bench-math's `pow` about 13,700.

## Setup

| What | Version | Where |
|---|---|---|
| ESP-IDF | v6.1.1 (the latest stable release on 2026-12-10; v6.2-beta1 is a pre-release) | `~/esp/esp-idf` |
| Toolchain | riscv32-esp-elf `esp-15.2.0_20251204` (gcc 15.2.0), picolibc (`CONFIG_LIBC_PICOLIBC=y`, ESP-IDF 6's default) | `~/esp/.espressif/tools` |
| QEMU | `esp_develop_9.2.2_20260417` (QEMU 9.2.2, machine `esp32c3`, the release ESP-IDF 6.1 pins; a newer `-20261109` exists) | `~/esp/qemu-riscv32` |
| Python | 3.12 for ESP-IDF (the machine's default `python3` is 3.15; see the tool's Traps) | `~/esp/bin/python3` |

**Footprint: 4.2 GB** (`du -sh ~/esp`): the riscv32 toolchain 2.7 GB, the ESP-IDF tree 744 MB, the downloaded archives 439 MB (`~/esp/.espressif/dist`, deletable), the Python environment 111 MB, gdb 154 MB, QEMU 17 MB and its libraries 4.2 MB. Outside `~/esp`: four Homebrew bottles fetched (not installed) into Homebrew's download cache.

QEMU's macOS build links Homebrew's `libgcrypt` and `sdl2`, which this machine lacks, so `idf_tools.py install qemu-riscv32` fails its self-check. Rather than `brew install` outside `~/esp`, the spike extracted the bottles into `~/esp/lib` and rewrote QEMU's install names (the tool's README has the steps). One cost: sdl2-compat without SDL3 opens a **modal dialog on the desktop** and hangs; one such process sat for about 25 minutes before it was found and killed.

## The sample

39 of the 262 corpus programs that emit C today (`esp32-spike list`): every 16th, every one that calls bench-math (8), every fifth that holds an f32, and eleven heavy ones named in `run.sh` (loops to the 100,000-step budget, recursion to depth 302 and to the 372 limit, `fib(15)`, cell-budget doublings). Tags (by the LIR's types and the source text, `esp32-spike list`): 11 with lists, 6 with strings, 1 with a map, 10 with f64, 6 with f32, 4 recursive past depth 10, and 10 with none of these (integers, control flow, records); 30 end in a value, 4 in a trap and 5 in the out-of-memory error.

Reproduce everything: `scripts/esp32-spike/run.sh <work dir>` (a few minutes: the emit about 50 s, a clean ESP build about 2 min, QEMU about 2 s for all 39 units and fbench; two QEMU runs gave identical cycle counts). Parity: its `compare` stage. Proven able to fail: changing `want4.txt`'s step count by one gives `flow::recursion_is_allowed DIFFER counts (1974, 0, 16)/(1975, 0, 16)` and `38/39 agree`.

## Measurements

### Memory a run needs

`min_limit` (in `programs.tsv`): the smallest `mem_limit` under which the interpreter's run equals its run under 64 MB, bisected by `esp32-spike emit`.

| Linear memory needed | Programs | Why |
|---|---|---|
| 65,760 (+16 for one) | 20 | the run block and the constants image, then one 64 KB chunk for the entry's argument and result area |
| 131,296 to 131,360 | 13 | a second 64 KB chunk: any allocation (a list, a string, a record on the heap) |
| 590,048 to 33,685,744 | 5 | `files::L40/L46/L52`, `budget::L77`, `strings::doubling_a_string_hits_the_cell_budget`: they run until a budget traps |

On the C3 (`=== heap` and `largest_block` in `esp.log`): **328,452 bytes free** at `app_main` across four regions (199 KiB of main RAM, 113 + 10 KiB of retention RAM, 7 KiB of RTC RAM, per the boot log), **188,416 bytes the largest block**, 155,648 once the unit's 32 KB task exists. A unit's limit is its `min_limit` or `CAP=147456`, whichever is less; under the cap the five heavy programs end, in the interpreter and on the C3 alike, in "the region is out of memory" instead of their desktop cell or step trap. A first run with `CAP=196608` crashed the chip: the test host's `calloc` returned NULL (it does not check) and the first store faulted.

The design doc's "about 400 KB of on-chip RAM on a C3" is the chip's SRAM; an ESP-IDF app with nothing else running gets 328 KB of heap in four pieces, and a run's linear memory must be **one** block.

### C stack

FreeRTOS's high-water mark of the unit's task right after the entry call (`stack_call`, bytes), gcc `-O2`:

| Program | Peak LIR depth | Stack at the call's end | Before the call |
|---|---|---|---|
| most (depth 1 to 12) | 1 to 12 | 288 to 388 | 288 |
| `flow::recursion_is_allowed` (`fib(15)`) | 16 | 564 | 288 |
| `review47_probes::L98` | 302 | 4,916 | 288 |
| `engine::L85` (traps at the 372 limit) | 372 | 6,036 | 288 |

About **15 to 16 bytes a frame** for these small recursive functions; a function with more live locals takes more, and the frame size is the compiler's, so it is a measurement per build, not a property of the LIR. With the default depth budget of 372, these programs fit in 8 KB; the host's printing needs about 200 more (`stack_peak`).

### Code size

`riscv32-esp-elf-size` of each unit's object from the ESP build (`sizes.tsv`), against an arm64 clang `-O2` object of the same file. Each unit includes bench-c's test host (one `case_0` of `printf`s, about 500 to 700 bytes), so the smallest unit is mostly host.

| | rv32 text, bytes | arm64 text, bytes |
|---|---|---|
| a unit (39): smallest, median, largest | 1,052; 1,548; 6,191 | 998; 1,819; 9,672 |
| `bench_math.c` (linked only by a unit that calls it) | 19,608 | not measured |
| the whole app: 39 units, `bench_math`, `fbench`, ESP-IDF | 201,426 text, 6,204 data, 248,870 bss | — |

Code runs from flash (4 MB in QEMU's image; the app partition is 1.5 MB), not from the heap, so code size does not compete with a run's memory.

### Time per call

QEMU under `-icount shift=0` retires one instruction per virtual nanosecond, and the C3's cycle counter (`esp_cpu_get_cycle_count`) counts 160 MHz of that virtual time, so **instructions = cycles x 6.25**. Calibrated every run: a 300,000-instruction loop reads 48,007 cycles and 300 us. **This is an instruction count, not silicon time**: on the real C3 a load, a taken branch, a multiply and a divide take more than one cycle, so "C3 time at one cycle per instruction" below is a lower bound. Native: the fastest of 200 warm calls on the M5 Pro (`mach_absolute_time`, a 42 ns tick), clang `-O2`; the C3 build is gcc `-O2`, so the two compilers differ too.

| Program | C3 instructions | C3 at 160 MHz, CPI 1 | M5 Pro native | Ratio, at least |
|---|---|---|---|---|
| `flow::recursion_is_allowed` (`fib(15)`, 1,974 steps) | 87,856 | 549 us | 4.75 us | 116x |
| `review47_probes::L98` (depth 302) | 22,869 | 143 us | 1.88 us | 76x |
| `engine::L85` (373 calls, then a depth trap) | 14,512 | 91 us | 0.21 us | 436x |
| `numbers::convert_f32_rounds_once` | 6,919 | 43 us | 0.08 us | 520x |
| `lists::list_fn_count_map_filter_flatmap_reduce` | 2,606 | 16 us | 0.04 us | 390x |

The other 34 calls take under one native tick. `budget::L26` (`while true {}` to the 100,000-step budget) takes 44 instructions on the C3 and 24 us natively: gcc evidently computes the step loop's end without running it, as C allows; its counts still agree.

### Soft float and bench-math

`fbench.c`: a dependent chain of N operations, each reading its second operand from a volatile; instructions per operation with the loop's 4 subtracted (the `u32_add` row is the loop).

| Operation | C3 instructions | C3 at CPI 1 | M5 Pro native | | Operation | C3 instructions | C3 at CPI 1 | M5 Pro native |
|---|---|---|---|---|---|---|---|---|
| u32 add (the loop) | 4 | 0.03 us | 0.24 ns | | f64 add | 100 | 0.65 us | 0.59 ns |
| u32 mul, div | 1, 1 | | | | f64 mul | 212 | 1.35 us | 0.72 ns |
| u64 add | 5 | | | | f64 div | 219 | 1.39 us | 2.15 ns |
| u64 mul | 10 | | | | f64 sqrt | 904 | 5.7 us | 3.6 ns |
| u64 div | 83 | 0.54 us | 2.4 ns | | f64 floor | 132 | 0.85 us | 1.4 ns |
| f32 add | 71 | 0.47 us | 0.59 ns | | f64 to i32 and back | 299 | 1.9 us | 3.7 ns |
| f32 mul | 113 | 0.73 us | 0.72 ns | | `bm_sin` | 3,822 | 24 us | 15 ns |
| f32 div | 109 | 0.71 us | 1.68 ns | | `bm_exp` | 2,941 | 18 us | 12 ns |
| f32 sqrt | 340 | 2.2 us | 2.9 ns | | `bm_log` | 4,368 | 27 us | 18 ns |
| | | | | | `bm_pow` | 13,659 | 85 us | 64 ns |

f32 costs half to two thirds of f64, not a tenth: both are libgcc routines (`__addsf3`, `__adddf3`...). An `f64` in a Bench program is about 100 to 200 instructions where an integer is one; a frame that calls `sin` per pixel or per sample is out of reach (a 1,000-sample audio block of one `sin` each is about 24 ms at CPI 1). The integer divide is one instruction only in QEMU's count; on silicon it is a multi-cycle operation.

### The math in the sample

The eight units that call bench-math (`sin`, `pow`, `fmod`, `sign`, the three roundings, `hypot`, `hypot3`) agree bit-exactly, as do the six with f32. bench-c's full golden sweep of bench-math (28,919 cases) was **not** run on the C3: it reads the goldens from files. Eight programs are a sample, not the sweep; a later leaf that embeds the goldens in an app would close it.

## What the runtime assumes of its host

From `riscv32-esp-elf-nm -u` of every unit's object and `bench_math.c`'s, and the emitted text up to the test host's marker:

| Need | Who | On the C3 |
|---|---|---|
| `setjmp`, `longjmp` | the runtime (`Cx.fail`, an internal error) | picolibc's; the five out-of-memory runs take this path and agree |
| `memset`, `memmove` (`memcpy` inlined) | the runtime | picolibc's |
| libm: `sqrt`, `floor`, `ceil`, `trunc`, `nearbyint`, `fabs`, `copysign` and their `f` forms (by op), `fmod`, `scalbn` | the emitted ops, `bench_math.c` | picolibc's, bit-exact on the sample |
| soft float and bit helpers: `__adddf3`, `__muldf3`, `__divdf3`, comparisons, conversions, `__clzsi2` | gcc on RV32IMC | libgcc |
| 64-bit integers | budgets (`u64`), every address (`A(a, off)` is a `u64` add), `i64` ops | multiword: an add is 5 instructions, a divide 83. Every memory access pays a 64-bit add; not measured apart |
| C recursion as deep as the depth budget | every call | a task's stack; 6 KB at depth 372 here |
| the linear memory, `mem_limit` bytes in one block | the **host** | the host allocates it; nothing in the emitted code calls `malloc` |
| `printf`, `calloc`, `free` | bench-c's **test host** only | no emitted code uses stdio or the heap |

Nothing in the emitted code or the runtime is desktop-only, and **nothing was changed or stubbed to build it**. What had to change, all in the build:

- **`-std=c11 -ffp-contract=off -Wall -Wextra` per file** on the emitted sources (`set_source_files_properties` in `esp/main/CMakeLists.txt`); ESP-IDF's own sources keep gnu17. RV32IMC has no fused multiply-add, so `-ffp-contract=off` changes nothing here, but the flag stays for an S3.
- **`-Wno-error=maybe-uninitialized` on `bench_math.c`**: gcc 15 at `-O2` reports `fq` in `__kernel_rem_pio2` as maybe uninitialized at `fw = fq[0] - fw`. `fq[0]` is written whenever `jz >= 0`, which gcc cannot prove; by reading the code, a false positive (not proven by a test). bench-c's README says the C is warning-free under clang only and that no real gcc ran here; this is the first gcc build. **The change it suggests for bench-c** (not made: out of scope): zero `fq` at its declaration (`double fq[20] = {0}`), or silence the warning for that function, so an ESP-IDF build with `-Werror` takes the file as it is.
- **The test host is not portable** (`harness.rs`, not the emitted code): `printf("%u")` of a `u32`, which is `unsigned long` under riscv32-esp-elf-gcc, and `for (u32 i = 0; i < 0u; i++)` when an entry returns no bytes (`-Wtype-limits`); both demoted to warnings for the units. Stage 4's export header must print with `PRIu32` and the like.
- **The app around it**: a 4 MB flash image, the 1.5 MB single-app partition, the task watchdog off (a long run starves the idle task), `-O2` (`CONFIG_COMPILER_OPTIMIZATION_PERF`, ESP-IDF's default is `-Og`), each unit in its own FreeRTOS task with an explicit stack.

## What it changes for the later leaves

### SSTB3o, the limits

- **Memory is the one hard limit.** A run's linear memory is one block, and the C3's largest is about 188 KB with nothing else running (less with Wi-Fi or BLE, not measured). A profile's `mem_limit` of about 128 to 144 KB is the safe number for the C3 under ESP-IDF; a run that needs more must be refused or must trap, never left to a NULL from `calloc`.
- **The 64 KB minimum chunk is a desktop number.** It sets the floor (65,760 bytes for a program that allocates nothing) and the step (one more chunk per growth). On the C3 it is the single biggest cost: a program with three chunks no longer fits. The chunk size should be a profile quantity (4 KB, say) so small programs need kilobytes, not 128 KB; that is a bench-lir change, with the interpreter, wasm and C kept in step by the existing parity tests.
- **Cells and memory should be one limit on a small target.** The default 10,000,000-cell budget means nothing under a 144 KB limit: the five budget programs ran out of memory, an internal error with no Bench site, before any cell trap. A profile that derives the cell budget from `mem_limit` (or a check that refuses a cell budget the memory cannot hold) turns that into a Bench trap with a site, which is what a user can act on.
- **Depth can stay a budget; the stack it needs is a report.** 372 frames took 6 KB here, but the bytes per frame are the compiler's and the function's. The check can report a depth budget times a measured or estimated frame size as a warning; the platform sizes the task's stack from it.
- **Code size is a report, not a limit**: units of 1 to 6 KB and bench-math at 20 KB, in 4 MB of flash.
- **Static state bytes** (the constants image, the run block) are inside the linear memory and count against `mem_limit`.
- **`emulates`**: f32 and f64 are 70 to 900 instructions an operation and bench-math's functions 3,000 to 14,000; the warning should name the cost per operation, as the design's `emulates` row says. 64-bit integers are cheap except division (83 instructions).

### GFDgRC, the platform

What an ESP-IDF template needs, from this app (`scripts/esp32-spike/esp/`):

- A `CMakeLists.txt` and `main/CMakeLists.txt` that compile the exported C with the README's flags per file, `bench_math.c` only when the unit calls bench-math, and the `fq` warning handled (or fixed in bench-c).
- An `sdkconfig.defaults`: target, `-O2`, flash size and partition, and the watchdog's handling: a step that runs long must yield, or the task watchdog must be told.
- A host that allocates `mem_limit` in one block and **checks it**, runs the step in a task whose stack comes from the depth budget, takes the clock from `esp_timer_get_time` (microseconds), and reports a trap and an internal error on the serial console; both paths work on the C3.
- QEMU as the test path works, with the macOS install caveat above; `-icount shift=0` makes a run deterministic in instructions, which a prerelease test can assert on loosely.

### Stage 4's C export: no freestanding option first

The emitted C needs a hosted C11 library only for `setjmp`/`longjmp`, `memset`/`memmove` and a handful of libm functions, all of which ESP-IDF's picolibc supplies bit-exactly on the sample. It uses no `malloc`, no stdio and no globals, so the ESP32 needs **no freestanding option**: a C export as it stands, with a host that supplies memory, is a platform. A freestanding option matters for a target without a libm or `setjmp` (a bare-metal or LoadHigh one), which is the backlog's "platform exports", not this stage. What stage 4 must do for the ESP32: keep the header's own code portable (fixed-width `printf` formats, no `u32` assumed `unsigned int`), take the memory from the host, and make no assumption about the stack the platform gives.
