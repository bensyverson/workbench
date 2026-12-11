# bench-c: C from the LIR, and bench-math in C

A verified `bench_lir::Program` turned into C11 text, and bench-math's fourteen `host_math` functions in C, bit for bit. A C build is 100% emitted C with no Rust in it (Ben, 2026-12-09; [the stage 3 plan](../../project/2026-12-09-stage-3-c-engine-plan.md), [the spike](../../project/2026-12-09-c-spike-findings.md)). This crate only writes C; running it as an engine (a child process over a pipe, compiler discovery, the cache) is [bench-child](../bench-child/README.md)'s, and the export's header is a later leaf.

```rust
use bench_c::{emit, Options, MATH_C};

let em = emit(&lir_program, &Options::default())?;   // Err(EmitError::Import { .. }) for an import with no C
std::fs::write("unit.c", &em.c)?;
// cc -std=c11 -O1 -ffp-contract=off -Wall -Wextra -c unit.c
// when em.math is not empty, also compile MATH_C (bench_math.c, same flags) and link with -lm
```

## API

| Item | Does |
|---|---|
| `emit(&Program, &Options) -> Result<Emitted, EmitError>` | the C for a program that verifies (the verifier's findings are the caller's to rule out first); never panics on a bad one, it answers `EmitError::Invalid` |
| `Options { line_of }` | a function from a span's file and byte offset to a source line, so a trap site's comment says `line 12`; without it the comment gives the bytes |
| `Emitted { c, math, platform, functions, functions_bytes }` | the unit's text; the `bm_*` functions it calls (link `MATH_C`); the platform functions it calls and the host defines (`bench_blob_size`, `bench_blob_copy`: a unit that reads a blob); each LIR function as `FnInfo { name, symbol, result }`, to call it from a wrapper |
| `EmitError` | `Import`: an import with no C library; `Invalid` |
| `RUNTIME_C`, `MATH_C`, `MATH_H` | `c/runtime.c` (already inside every unit), `c/bench_math.c` and its prototypes |

## The shape of the C

- **One linear memory, the LIR's own addresses**, so the bytes, the run block and the hashes are the interpreter's and wasm's. A `Cx` holds `mem` (the host's buffer, `mem_limit` zero bytes), `mem_len`, and a `jmp_buf` for internal errors. **No globals**: every function takes `Cx *x`; the only file-scope object is the constants image, `const`. A later header wraps the body in open/init/step/close without a rewrite.
- A LIR function is a C function `f<id>_<name>(Cx *x, <params>)` returning a struct of its status (`s`) and results (`r0`...), or `void`. A trap is `rb_trap(...)` and `return (R){ .s = 2 }`, as the status protocol says; locals are `l<n>`, declared at the top, structured control is `goto` (a `Block`'s label after it, a `Loop`'s before), `BrTable` a `switch`.
- `bench_begin(x, steps, cells, depth)` starts a run as `Machine::begin` does (memory cleared, budgets written, the image placed at `Program::data_base`). `bench_chunk` is `rt_chunk`: 0 past `mem_limit`, and the prelude's allocator then records `memory` and runs `bench_halt` (the LIR's `Halt`: a `longjmp(x->fail)` like `bench_die`). **A host's `setjmp` branch reads the run block's trap record first**: a kind there (`RB_TRAP_KIND`) is the run's trap, at `RB_TRAP_SITE`; none is an internal error, `x->why`. `RB_ALLOC_SITE` holds the site plus one (bench-lir's README, "Out of memory"). The live params are bytes in the image, written by the host before a call; the C reads them like a constant.
- Budgets are the run block's, as bench-rt's `Meter` counts. The heartbeat (`bench_rt::beat` at every `BEAT_STEPS`) is not emitted: a parent stops a runaway by killing the process. 
- **The frame ceiling is the interpreter's** (bench-lir's README, "Depth ceiling"): every function counts a frame and its locals' words on entry (`bench_push`) and uncounts them before it returns, and a call past `MAX_FRAMES` frames or `MAX_STACK_WORDS` words traps `depth` at the latest `Enter`'s site, with the interpreter's counts (the record is written and the run `longjmp`s, as on a halt); with no `Enter` yet it is an internal error. Recursion is C recursion, so **the host gives the thread a stack that holds the ceiling**: up to `MAX_FRAMES` frames of the widest function that recurses, or the run dies of the host's stack (the tests use bench-rt's `NATIVE_STACK_CAP`, 256 MiB; sizing and refusing is the host's, not this crate's).
- **`-DBOUNDS`** checks every memory access, and an integer division by zero or of the lowest value by -1, and turns a bad one into an internal error (`bench_die`: `x->why`, then `longjmp(x->fail)`), the interpreter's `LirError::Internal`. Without it an access is unchecked and a division by zero gives 0.
- `f32` is `float`, a float to an integer saturates (NaN gives 0), `Min`/`Max` are wasm's, `Nearest` is `nearbyint` (the default rounding mode).
- Comments say what a reader needs: the LIR function name, each trap site's kinds, Bench function and span (and line).

Compile with **`-ffp-contract=off`** (both C files also say `#pragma STDC FP_CONTRACT OFF` under clang, whose default fuses within an expression; an explicit `-ffp-contract=fast` or `-Ofast` beats the pragma, and gcc ignores it): a fused multiply-add changes bits (22 of 12,823 golden cases of `sin`, `cos`, `exp`, `hypot3` differ without it; with `-ffp-contract=fast` on arm64 clang, `sin`, `cos`, `tan`, `exp`, `log`, `atan2`, `pow`, `hypot` and `hypot3` all do). clang accepts the flag (tested: Apple clang 21); gcc accepts it too (its manual documents `-ffp-contract=off`; **not run here**: this machine has no real gcc, and the tests skip gcc cases with a note); MSVC has no equivalent flag (`/fp:precise` leaves contraction off unless `/fp:contract` is given; unverified). Emitted code is warning-free under `-Wall -Wextra` (clang tested). The emitted unit includes `<math.h>`, `<setjmp.h>`, `<stdint.h>`, `<string.h>` and needs libm for `sqrt`, `floor` and the rest.

## bench-math in C

`c/bench_math.c` (prototypes `c/bench_math.h`) holds `bm_sin`, `bm_cos`, `bm_tan`, `bm_exp`, `bm_log`, `bm_atan2`, `bm_pow` (V8's `ieee754.cc`, `scripts/parity/math-oracle/`, with only the C++ spellings changed: license in `crates/bench-math/LICENSE-V8`), and `bm_sign`, `bm_hypot`, `bm_hypot3`, `bm_fmod` and the three roundings `bm_round_half_up|away|even` (bench-math's own, `src/basic.rs`). The emitter names them from the `host_math` import names (`sin`, `roundHalfEven`, ...). The functions keep no state.

## Tests

`cargo test -p bench-c` (about 3 s wall; clang only on a machine with no gcc):

| File | Holds |
|---|---|
| `tests/it/math.rs` | every case of `crates/bench-math/tests/golden` (sin, cos, tan, exp, log, sign, round, atan2, pow, hypot, hypot3: 28,919 cases) bit-exact at `-O0`, `-O1`, `-O2` under each compiler found, and the other two roundings and `fmod` against bench-math's Rust on a generated sample; a control that `-ffp-contract=fast` breaks the goldens on arm64, 30,000 random inputs per function against bench-math's Rust, and a sanitizer run (one signed left shift in `pow` was undefined) |
| `tests/it/ops.rs` | every unary, binary, conversion and reinterpret at every type over edge values against `bench_lir::ops` |
| `tests/it/forms.rs` | hand-built programs for control flow, memory widths, copy and fill, conversions, budgets (tick, enter, charge, hold, settle, reserve, trap, fail, status calls), the heap statements through the real prelude, math imports, the param table, bounds mode and an out-of-memory chunk: interpreter and C agree on value, how it ended, the trap record, counts, live blocks and a hash of all memory, at `-O0`, `-O1` and with `-DBOUNDS`; refusals by name |
| `tests/it/corpus.rs` | bench-ir's corpus: every program that lowers emits C that compiles under `-Wall -Wextra -Werror` (one in eight under `-DBOUNDS` too), and samples run as the interpreter does: plain, at the exact budget edges and under clang's sanitizers. `#[ignore = "prerelease"]`: every program under `-DBOUNDS`, the wider budget-edge and sanitizer samples, and all of them run at three flag sets |
| `tests/it/probes.rs` | review probes: constant operands of every type (a negated negative constant once emitted `--c`), the hand-built programs under clang's sanitizers (`undefined`, `float-cast-overflow`, `address`, as `ops.rs`, `math.rs` and `corpus.rs` also run them), and the frame ceiling on a large stack: deep recursion at, below and past `MAX_FRAMES`, wide frames at `MAX_STACK_WORDS`, the ceiling met inside a heap operation, and uncounted runaway recursion |
| `tests/it/golden.rs`, `tests/golden/*.c` | the emitted C of six small programs; `BLESS_GOLDEN=1` rewrites them, then read the diff by hand |

## Traps

- **A raw memory hash differs between the interpreter and C only where a NaN's sign bit differs** → expected at `-O1` and above (the optimizer picks the operand order when two NaNs meet); compare memory exactly at `-O0` only, as `harness::parity` does. (confirmed 2026-12-09)
- **A test of C's output pipe hangs** → write the child's stdin on a thread: its output fills the pipe before the input is all in. (confirmed 2026-12-09)
- **`clang: error: -lm: 'linker' input unused` under `-Werror`** → leave `-lm` off a `-fsyntax-only` compile. (confirmed 2026-12-09)
- **`gcc` on macOS is clang** → `tests/it/cc.rs` takes `gcc` only when `--version` does not say clang. (confirmed 2026-12-09)
