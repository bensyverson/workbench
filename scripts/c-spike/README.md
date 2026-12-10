# c-spike: C emitted from the LIR, run as a child process

A disposable spike (leaf `ZmQzYQ`; [the findings](../../project/2026-12-09-c-spike-findings.md)). It emits C11 from the LIR of two Programs (the FM voice, `scripts/interp-speed/fm.bench`, and the optics port with its timing driver), compiles it with `cc -std=c11 -O2 -ffp-contract=off`, runs it as a child process fed over a pipe, and holds every call to the LIR interpreter. It is **not a workspace member** (its own `[workspace]` and `Cargo.lock`, a copy of the root's, so `--offline` builds work): the gate never builds it, and the repository's `cargo fmt`/`clippy` do not cover it (run them with `--manifest-path scripts/c-spike/Cargo.toml`; both are clean).

## Build and run

```sh
export CARGO_TARGET_DIR=<a folder outside the repo>   # the crate's own target/ is git-ignored too
export C_SPIKE_DIR=<scratch folder>                    # the emitted .c files and child binaries (default: $TMPDIR/c-spike)
cargo build --release --offline --manifest-path scripts/c-spike/Cargo.toml
B=$CARGO_TARGET_DIR/release/c-spike
$B inspect fm|optics                 # the LIR's imports, primitive table and statement histogram
$B emit fm|optics out.c              # the C
$B parity all [-O0|-O1|-O2] [--bounds]   # value, trap, counts, live blocks, result bytes and a memory hash, every call, every cut budget
$B time compile | pipe | bridge | step fm|optics [-O2] [--bounds]
$B rank [instants]                   # bridged primitives per step, over examples/gallery/gallery.json
cc -std=c11 -O2 -ffp-contract=off -Wno-comment -o <out> scripts/c-spike/c/goldens.c scripts/c-spike/c/bmath.c -lm && <out> crates/bench-math/tests/golden
```

Environment knobs, for proving the comparison can fail: `C_SPIKE_CC_EXTRA="-ffp-contract=on"` (a flag after the fixed ones), `C_SPIKE_MUTATE='from=>to'` (a text edit of the emitted C), `C_SPIKE_LOCATE=1` (print the first differing bytes of a mismatch), `C_SPIKE_PAGE=<bytes>` (the memory-diff page of the bridge, default 4096).

## Shape

| File | Does |
|---|---|
| `src/emit.rs` | LIR to C: a C function per LIR function (results in a struct), locals at the top, structured control as `goto`, every access through the one linear memory `M` at the LIR's own addresses; refuses by name what the two Programs do not use (`f32`, `br_table`, `hold`/`settle`/`reserve`, `dup`/`drop`/`unique` statements, `reinterpret`, live params, imports other than six) |
| `c/rt_head.c`, `c/rt_main.c` | the runtime (memory, run block, `ops.rs`'s scalar meaning, `Region::chunk`) and the child's protocol loop (CALL, PING, bridge callbacks, DUMP) |
| `c/bmath.c` | `sin`, `cos`, `exp` and their kernels taken from V8's `ieee754.cc` (`scripts/parity/math-oracle/`), `sign` and `hypot3` from bench-math |
| `src/reference.rs` | the LIR interpreter's run of one entry call as `LirEngine::run` makes it, kept as a `Step` |
| `src/engine.rs`, `src/child.rs` | the parent's side of the pipe; a bridged call is served here by bench-lir's own `Bridge` over a mirror of the child's memory |
| `src/parity.rs`, `src/timing.rs`, `src/rank.rs` | the three commands |
| `optics-entries.bench` | scalar-argument entries over the optics port (the double gauss lens built inside the call), generated once from `ports-optics.json` |

## Traps

- **A raw memory hash differs only where a NaN's sign bit differs** → expected at `-O1` and above (the compiler picks the operand order when two NaNs meet); `parity` counts it separately and the canonical state hash writes every NaN the same. (confirmed 2026-12-09)
- **`cc` without `-ffp-contract=off` gives different bits in `sin`, `cos`, `exp`, `hypot3`** → keep the flag; 22 of 12,823 golden cases differ without it. (confirmed 2026-12-09)
- **The spike no longer builds** → it measures the primitive bridge, retired by leaf `czgkt5`; check out `2ce44cae` to run it. (confirmed 2026-12-10)
- **Timings move 2x between runs** → other agents build on this machine; print `uptime` beside a run and compare ratios within one. (confirmed 2026-12-09)
