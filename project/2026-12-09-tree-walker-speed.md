# The tree walker, faster: a profile-driven pass on bench-eval

*2026-12-09, leaf `WkGZld` (interp82), under `4uPY4Y` (the Rust suite's 98 s against its 30 s budget). Question: how much faster can bench-eval's tree walker get without a new IR, a new dependency or a Cargo profile change, with results, traps and counts exactly the same? It is the reference engine, the fallback, native `wb`'s engine and what every Rust test runs.*

## The short answer

**About a quarter less time in a release build and about a third less in the debug build the tests run, on all four workloads, with no change to any result or count.** Nine changes were kept, five tried and dropped. The rest of the time is spread thin over dispatch, value clones and drops, and allocation: the next real step is a compact form for the walker (below), not more spot fixes.

| Workload | release before | release after | debug before | debug after |
|---|---|---|---|---|
| Lens Bench design `init` (double Gauss) | 48.5 ms (605 M cycles) | 34.4 ms (438 M), **-28%** | 67.3 ms (780 M) | 39.0 ms (490 M), **-37%** |
| FM voice, 1 s at 44.1 kHz | 163.9 ms (1885 M) | 125.6 ms (1477 M), **-22%** | 229.4 ms (2562 M) | 145.0 ms (1650 M), **-36%** |
| Spot, 24 by 24 pupil grid, 3 wavelengths (1,224 aimed rays) | 121.9 ms (1370 M) | 90.9 ms (1008 M), **-26%** | 158.1 ms (1888 M) | 96.8 ms (1121 M), **-41%** |
| PEG, 200 statements | 69.8 ms (828 M) | 55.5 ms (650 M), **-21%** | 86.5 ms (995 M) | 60.7 ms (710 M), **-29%** |

Times are the median of 7 runs, one process each build, back to back at load average 7.8 to 9.1 (`uptime`, 16:14); the cycle counts (in parentheses, for three runs of the workload in one process) are the figures to trust, since they barely move with load. "Debug" is the dev profile the tests build, where bench-eval, bench-rt, bench-check and bench-syntax are opt-level 3 but nothing is inlined across crates (no LTO); that gap is why the debug build gained more.

Every run printed the same result and counts before and after: lens `steps 45201 depth 8 cells 23345` (state shown 33,123 characters); fm `{9.754192371838391, 0.9993501687868661, 44100}`, `steps 396925 depth 3 cells 44116`; spot `{-18346.098000588205, 1224, 1224}`, `steps 87628 depth 3 cells 53208`; peg `{200, 4901, 38388, 1300}`, `steps 197084 depth 33 cells 81835`.

## Workloads and commands

`crates/bench-eval/examples/walker_speed.rs` (new) holds the four workloads, fixed for the whole pass: Lens Bench's design `init` hook on `examples/double-gauss.bench`, built and run each time (the build is under 1% of it), read from `examples/lens-bench/packages/lensbench/` as the package's manifest lists its modules; `voice(220, 1, 44100)` from `scripts/interp-speed/fm.bench`; `spotWork` from the optics port plus `scripts/interp-speed/optics-driver.bench` on the `double-gauss@1000000` system of the optics golden; `pegWork` from the PEG port plus `scripts/interp-speed/peg-driver.bench` on the calculator grammar and the retired `time.mjs`'s generated text. It borrows `tests/ports_common/` for the goldens and the JSON argument shapes (three small `pub fn`s added there).

```sh
cargo run --release -p bench-eval --example walker_speed all --reps 7     # medians, results and counts
cargo run -p bench-eval --example walker_speed all --reps 7               # the debug figure
/usr/bin/time -l target/release/examples/walker_speed <workload> --reps 2 # "cycles elapsed", "instructions retired"
# profiles: a release build with symbols, in its own target folder (the release profile strips them)
CARGO_PROFILE_RELEASE_STRIP=none CARGO_PROFILE_RELEASE_DEBUG=1 cargo build --release -p bench-eval --example walker_speed --target-dir target/prof
target/prof/release/examples/walker_speed lens --loop 7 &   # then: sample <pid> 5 1 -file <out>
```

**Method.** Wall times moved 5 to 30% with the load other agents put on the machine, more than most single changes gain, so each change was judged by the cycles and instructions `/usr/bin/time -l` reports for one process, each binary run twice, interleaved with the one before it; those repeat within about 1%. A change was kept when its cycles fell on the workloads it targets and rose on none.

## What was kept, in order

Gains are cycles against the build before the change, release (debug where it differs).

| Change | Where | Gain |
|---|---|---|
| **Member reads borrow their object from the frame** (`path_ref`): `a.b.c` on a local reads the field in place instead of cloning the record's handle at each link and dropping it after | `eval.rs` | lens -17%, spot -15%, peg -9%, fm -5% (wall time, A/B rounds; the largest single change) |
| **`Val`'s drop returns early, inlined, unless the handle is the sole owner**, and a sole owner whose items hold nothing nested skips the work list | bench-rt `value.rs` | -2 to -4% (wall), kept with the change above |
| **Primitives stop allocating their name**: the trait's `core_call` built a `String` from the declaration for every `sqrt` or `push`; the machine's own `core_call` borrows it | `interp.rs` | -2% on all four |
| **Numbers short-cut `eval_binary`**: two floats or two ints compare or compute there, without moving through `val_eq`, `val_cmp` and `arith` | `eval.rs` | lens -2%, spot -2%, fm -1% |
| **A field read skips the derived-field lookup** when no record has a derived field; literals look their type up once; name reads compute their span only for an error | `eval.rs` | -2% instructions |
| **`#[inline]` on the small cross-crate accessors** (`ExprId::index`, the AST's `Index`, `CheckedFile::expr`, `Checked::file` and `decl`, `Types::kind` and `optional_inner`, the meter's charges, `num::float_binop`, `Val::as_*`, `Decl::head`) | bench-syntax, bench-check, bench-rt | release none (LTO already inlines them); **debug -13 to -18%**, then -1 to -2% more |
| **Primitive calls of up to four arguments, none `inout`, take them from the stack**, not a vector | `call.rs` | -2% |
| **A record literal builds its field vector directly**, no `Vec<Option<Val>>` beside it | `eval.rs` | -1 to -2% |
| **The member arm matches its resolution once**: `eval_name_res` ran for every field read before the object was evaluated | `eval.rs` | lens -2%, spot -2% |
| **`xs[i]` with both sides paths of locals reads in place** | `eval.rs` | peg -5%, fm and spot -1.5% |
| **Assignments to a local or a field of one store in place** (`assign_local`): no `Place` built, one walk instead of a read and a write, and a compound operator takes the old value, so `s += t` on an unshared string appends instead of copying | `stmt.rs` | fm -6%, peg -4%, lens -2%, spot -1.5% |
| **A frame's locals are filled with `resize_with`**, not `vec![Val::Unit; n]`, which clones into each slot (the PEG port's frames hold 67) | `interp.rs` | peg -2% instructions |

**What keeps them honest.** None moves a charge: steps are charged by the same `tick` calls on the same paths, and cells by the same `charge` calls; every workload's counts above are unchanged. `crates/bench-eval/tests/it/walker_paths.rs` (new, 11 tests) holds the cases a shortcut could get wrong: a string, list or record shared with another local stays unchanged after `+=` or a field store, the assigned value runs before the store and may change the target (`p.x += bump(&p)`), an overflow in a compound assignment still traps, a compound string assignment charges the same cells, an out-of-range `xs[i]` still traps, a missing map key still gives `none`, an optional link still short-circuits, and a param reached through a local record reads the value `set_param` set last. They were green on their first run and pass unchanged on the code before this pass (checked with the source changes set aside as a patch): they pin behavior, they do not prove a fix. The IR parity sweeps (`cargo test -p bench-eval -p bench-ir -p bench-lir -- --ignored`) compare values, traps and counts with the IR engines.

**One deliberate edge.** `assign_local` moves the old value out before the operator runs, so if the operator traps (an overflow, a capacity or cell trap), the local or field is left as `Unit`. A trap ends the run and stores nothing (`inout` store-back skips it), and the debugger traces the IR engine, not this one, so nothing can read the slot; but a future host that kept running a frame after a trap would see it.

## Tried and dropped

| Change | Result | Why dropped |
|---|---|---|
| A pool of spare vectors for frames and argument lists | peg -5% instructions, cycles flat, lens a little worse | the pool's bookkeeping ate the saved `malloc`; macOS's allocator is fast at these sizes |
| Argument vectors on the stack for declared-function calls (as for primitives) | no change | the frame's own vector remains; one allocation of two is not enough to show |
| A hand-written `Clone` for `Val` with the numbers inlined | no change | the derived clone was already cheap |
| A lazily made `HashSet` in `==` | no change | creating an empty set costs nothing measurable |
| Inline storage for a place's path (`[Proj; 2]` before a `Vec`) | fm -3% instructions, the others +1% | a `Place` grew to over 100 bytes, moved by value; the in-place assignment above removed most of these places anyway |
| The local-read case inlined in `eval_spine` | under 1% | not worth growing the spine's frame, which the stack budget measures |

## What is left, and the options

The profile after the pass is flat: in a Lens Bench `init`, no function holds more than about 9% of the self time; the top is `Val`'s drop glue (about 8%, out of line, called after nearly every expression), then the dispatch functions `eval_rest`, `eval_spine`, `eval` (each 6 to 8%), `eval_binary`, `float_binary`, `member` and `eval_name`, then `malloc` and `free` together (about 12%: argument and frame vectors, records as an `Rc<Rec>` plus a field `Vec`, vectors as `Rc<[f64; 4]>`). That is the shape of a tree walker over `Result<Val, Flow>`, not a pathology.

| Option | Estimated gain | Cost |
|---|---|---|
| **A compact form for the walker** (out of scope here): lower each body once to a flat array of nodes with operands as indices, each node's resolution, type kind, slot and span copied in (no `ExprInfo`, `TyKind` or AST lookups at run time), literals pre-made, calls with their frame size and parameter slots known | 2x to 3x over today's walker (typical for a pre-resolved tree or closure compilation over an AST walk; not measured here) | large: a second form of every expression rule beside bench-ir, held to it by the parity tests; bench-ir's interpreter is already such a form and is slower than the walker (2026-12-05 spike), so its interpreter would be the thing to speed up instead |
| **Records as one allocation** (`Rc<[Val]>` with the declaration in a header, or the fields inline) | 3 to 6% where records are made per step (lens, spot, fm) | touches every reader of `Rec` in bench-rt, bench-ir, bench-lir and the encodings |
| **Primitives dispatched by an id the checker assigns**, not by comparing name strings on every call | 1 to 3% on primitive-heavy code (fm, optics) | a new table shared by the checker, bench-rt and the IR engines |
| **A fast hasher for `OrderedMap`'s index** (a hand-written FxHash-style hasher in wb-base; SipHash showed 3 to 5% on PEG) | 3 to 5% on map-heavy code, none elsewhere | changes every map in the kit, JSON objects included; an adversarial key set could collide (only a local workbench's own data reaches it) |
| **Reuse a temporary's vector in vector arithmetic** (`a + b * c` makes three `Rc<[f64; 4]>`; the unshared one could be written in place) | 1 to 2% on optics | small; vectors are a minor share today |
| **bench-math at opt-level 3 in the dev profile** (it is opt-level 0 there; `sin` and `exp` run unoptimized in every debug test) | debug FM several percent | a Cargo profile change, which this brief forbids; noted for whoever owns the profile |

> **Done, 2026-12-09 (later the same day):** Ben approved the profile change; the workspace `Cargo.toml` now builds bench-math, and wasmi's crates, at `opt-level = 3` in the dev profile.

## Reproduce

```sh
cargo build --release -p bench-eval --example walker_speed && target/release/examples/walker_speed all --reps 7
cargo build -p bench-eval --example walker_speed && target/debug/examples/walker_speed all --reps 7
for w in lens fm spot peg; do /usr/bin/time -l target/release/examples/walker_speed $w --reps 2 2>&1 | grep -E "cycles|instructions"; done
```

The "before" figures were taken from the same example built on `527700af` (the commit this pass started from) with the source changes set aside as a patch.
