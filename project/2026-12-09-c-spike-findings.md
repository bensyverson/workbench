# The C spike: C emitted from the LIR, run as a child process

Leaf `ZmQzYQ` (chapter 2, stage 0; [the converge](2026-12-08-chapter-2-converge.md) rows 8, 12 and 13). A disposable emitter, a child process and a comparison against the LIR interpreter, in [`scripts/c-spike/`](../scripts/c-spike/README.md) (a crate outside the workspace; every command below is in its README). Measured 2026-12-09 on the M5 Pro (18 cores, Apple clang 21, `cc -std=c11 -O2 -ffp-contract=off`) while other agents built: `uptime` load averages sat between 10 and 23 and are printed beside each run in the raw output below; a figure that looked off was repeated, and the spread is stated where it matters.

## The four questions

1. **Is parity exact? Yes, with one NaN caveat.** 2,903 calls (2,334 FM, 569 optics) were run on both engines, 2,637 of them ending in a trap (each base call run again with its steps, cells and depth budget cut one short, to half, to one and to zero, plus two `conversion` traps from FM's `NaN` and `1e30` seconds). Four trap kinds came up: `steps`, `depth`, `cells` and `conversion`; the Programs' other `TrapIf`s (18 in FM, 15 in optics: index, overflow, capacity) were never taken by these inputs, so their parity is argued by the same emitted code, not shown. On each call the C child and the interpreter agree on how it ended (value, failure or trap, with the trap's kind and site), the counts (steps, cells, peak depth), the live blocks, the copies, the result's bytes and a hash of the whole memory. **0 mismatches** at `-O0`, `-O1`, `-O2` and `-O2` with every access bounds-checked. At `-O1` and above 14 optics calls (every one with a `NaN` angle) differ in 157 aligned words that are a NaN on both sides and differ only in the sign bit; at `-O0` none do. IEEE 754 does not say which operand's sign a binary operation takes when two NaNs of different sign meet, and the optimizer orders operands as it likes. wb's canonical state encoding writes every NaN as one quiet NaN (`crates/bench-rt/src/binary.rs`), so a state hash is unaffected; a consumer that compared raw bytes, or read a NaN's sign, would see it. bench-math's `sin`, `cos`, `exp`, `sign` and `hypot3` are bit-exact in C: 12,823 golden cases, 0 differ, with `-ffp-contract=off`; without it (clang's default on arm64) 22 differ, and FM parity breaks (413 mismatches).
2. **A compile is 0.2 to 0.35 s at `-O2`.** FM 230 ms and optics 353 ms (medians of 5), of which `cc`'s own start is 53 ms; `-O1` 189 and 297 ms; `-O0` 82 and 101 ms. The front end and the emitter take 1 to 3 ms. Generated code runs 11x slower at `-O0` than at `-O2` (29 ms against 2.6 ms for one second of voice), so `-O1` (about the same speed as `-O2` here, 2.5 ms) is the cheaper pick.
3. **The pipe is negligible at audio block rate; the bridge is not.** A round trip of an 8-byte ping is 5.0 us (p99 8.8 us); a whole call of an entry with nothing in it is 6.7 us (includes clearing and re-placing the memory). An FM block of 128 samples (2.9 ms of audio) takes 8 us in C, 16.5 us with the pipe, against 670 us on the LIR interpreter: the pipe and call overhead is 0.2 to 0.3% of the block. A *bridged* primitive costs about 23 us a call with 4 KB memory pages (1 call: 29.8 us against 6.7 us for the same call with none) and about 18 us with 256-byte pages, because the child's heap has to be on the parent's side for bench-lir's `Bridge` to read arguments and write the result. With the optics Program's 328 bridged calls the C engine is **no faster than the interpreter** (a spot-diagram call: 5.7 ms round trip, 5.3 ms interpreted, 0.075 ms of it C compute).
4. **Which primitives to port first (the rank, below).** An audio Program (all 13 FM patches, 5,200 steps) crossed the bridge **0 times**: the C engine is useful for it today. The playground crosses it 849 times a step on average, six primitives making 93% of them (`get`, `String.chars`, `String.units`, `reversed`, `chars`, `contains`); Lens Bench crosses `indexed` and `last` about 9 times a step; Epidemic and Fields never step headless (below).

## How the comparison is made

A "step" here is one call of an entry (`voice`, `dgSpot`, ...): these two are functions, not Programs with `init` and `step` hooks, so there is no resident state; each call starts a fresh region as `LirEngine::run` does. Both sides run the entry wrapper over the same layout and the same prelude, so addresses, counts and every byte of memory are comparable: the C child's `rt_chunk` is `Region::chunk`, its constants image is placed at `DATA_BASE`, and a hash (words, multiply, fold; the same in Rust and C) covers memory from the null guard to the end of the last chunk. That is stricter than wb's state hash (typed, NaN-canonical) and it is not the same function: the canonical hash over the C child's memory (bench-lir's `Resident::hash` over a mirror region) was not built.

Arguments are written by bench-lir's codec into the interpreter's region and the args area's bytes are sent to the child, so only scalar arguments are supported; the optics entries (`scripts/c-spike/optics-entries.bench`) build the double gauss `System` inside the call from the golden's surfaces and catalog (which is also what makes the optics Program bridge: `parseCatalog` uses `split`, `trim`, `toF64`, `get`, `indexed`).

**Proof the comparison can fail** (each a mutation, then the count of mismatches; `parity all` unless noted): `-ffp-contract=on` gives 413 mismatches on FM, 0 on optics; `-ffp-contract=fast` 1,040 and 80; a `Tick` that traps one step late (`C_SPIKE_MUTATE='if (left == 0)=>if (left == 1)'`) 848 on FM; one digit of `sin`'s `S1` constant 1,030 on FM. Contraction `on` breaks only `bmath.c` (clang fuses within one expression, and the emitted C is one operation a statement); `fast` fuses across statements and breaks the emitted code too.

## Parity, by command

`c-spike parity all [-O0|-O1|-O2] [--bounds]` (raw output at the end). Counts per run: FM 2,334 calls (212 value, 2 `conversion`, 848 steps, 636 depth, 636 cells traps); optics 569 calls (54 value, 206 steps, 156 depth, 153 cells traps) and 67,005 bridged calls served by the parent. Memory hashed: 283 MB (FM), 66 MB (optics). The comparison names the first difference of a call; `C_SPIKE_LOCATE=1` prints the first differing bytes.

What is emitted and what is refused by name: every statement and operation the two Programs use (905 and 2,999 LIR statements, 20 and 56 functions, `i32`, `i64`, `f64`, `Copy`, `Fill`, `Alloc`, the budget statements, six imports). Refused: `f32`, `reinterpret`, `br_table`, `hold`, `settle`, `reserve`, `dup`/`drop`/`unique` statements (inline-rc has expanded them in both), live params, and the imports `log`, `tan`, `atan2`, `pow`, `hypot`, `roundHalfUp`, `roundHalfAway` and `roundHalfEven` (the other eight of the fourteen `host_math` names; `sin`, `cos`, `exp`, `sign`, `hypot3` and `fmod` are done). Not emitted on purpose: the heartbeat `bench_rt::beat` in `Tick` (a parent that wants to stop a child kills it). An access outside memory is undefined behavior unless built with `-DBOUNDS`, which makes it the interpreter's internal error (parity holds with it on; its time cost is below this machine's noise on FM: 2.3 to 3.0 ms a second of voice either way).

**Hooks into bench-lir that were not public** (reported, not added): `host_math` (restated for six imports in `reference.rs`), and a resident session's bridge counter (so `rank` runs each step on a fresh `LirEngine`).

## Compile

`c-spike time compile` (raw output below; load 11, repeats of 5 with min beside median):

| | FM | optics |
|---|---|---|
| LIR | 20 functions, 905 statements | 56 functions, 2,999 statements |
| C | 76 KB (33 KB functions) | 178 KB (120 KB functions) |
| front end (check, bench-ir, LIR, passes) | 1.0 ms | 2.1 ms |
| emit | 0.3 ms | 0.8 ms |
| `cc -O0` | 82 ms | 101 ms |
| `cc -O1` | 189 ms | 297 ms |
| `cc -O2` | 230 ms | 353 ms |

`cc -O2` of `int main(void){return 0;}`: 53 ms. The first-run cost the converge worries about is therefore a quarter to a third of a second a Program, once per build of the Program's hooks; a slider edit that keeps the program's shape would reuse the binary (the cache the wasm path already has, keyed on shape: not built here).

## Step and pipe

`c-spike time step fm` and `time step optics` (columns: the interpreter's entry call; the child's entry call less the time it waited on the parent inside bridged calls; the parent's whole round trip; medians; load 11 to 13):

| call | LIR interpreter | C child | round trip | callbacks |
|---|---|---|---|---|
| `voice`, 0 samples | 18 us | under 1 us | 6.8 us | 0 |
| `voice`, 128 samples (2.9 ms) | 670 us | 8 us | 16.5 us | 0 |
| `voice`, 441 samples (10 ms) | 2.41 ms | 32 us | 43 us | 0 |
| `voice`, 44,100 samples (1 s) | 229 ms | 3.0 ms | 3.05 ms | 0 |
| `dgSpot(7, 0.15)` | 5.30 ms | 75 us | 5.73 ms | 328 |
| `dgRaw(17, 0.1)` | 1.23 ms | 20 us | 5.68 ms | 328 |

An earlier run at load 10 gave 2.26 ms for the second of voice; the spread is 2.3 to 3.0 ms. **Calibration:** the interpreter's 4.97 us a sample (229 ms / 44,100) agrees with `wb bench run <fm.bench> voice [440.0, 5.0, 44100.0] --engine lir`: 4,918 ns a sample from the difference of two sizes (7 runs each, `scripts/interp-speed/README.md`'s method). The same method on `--engine wasm` (wasmi, native; `target/release/wb` of the main checkout, built 2026-12-09 18:34, not rebuilt here) gives **556 ns a sample**, so on FM the C engine (51 to 68 ns a sample) is 8 to 11x faster than wasmi and 70 to 100x faster than the interpreter.

`c-spike time pipe` (load 11): ping round trip, median / p99 / max: 8 bytes 5.0 / 8.8 / 36 us; 256 bytes 6.3 / 16.1 / 96 us; 4 KB 7.1 / 23.2 / 148 us; 64 KB 30 / 72 / 125 us. An earlier run at load 10 to 18 gave p99 17.8 us and one 589 us outlier: under load the pipe has a tail, and a block's 2.9 ms is still 5x that.

## The bridge

`c-spike time bridge` (load 11; `C_SPIKE_PAGE` is the diff page of the memory sync, both ways):

| call | LIR interpreter | round trip, 4 KB pages | 1 KB | 256 B | bytes up / down, 4 KB |
|---|---|---|---|---|---|
| `bridgeNone` (no bridged call) | 3.5 us | 6.7 us | 7.5 us | 7.5 us | 0 / 0 |
| `bridgeOne` (one `split`) | 7.8 us | 29.8 us | 26.7 us | 25.1 us | 4.1 KB / 12.3 KB |
| `dgBuild` (328 bridged calls) | 784 us | 5.44 ms | 4.76 ms | 4.28 ms | 2.29 MB / 2.63 MB |

So one bridged call costs about **23 us** at 4 KB pages (29.8 - 6.7), 19 us at 1 KB and 18 us at 256 B; in `dgBuild` 16.6, 14.5 and 13.0 us a call. Of the 16.6: the parent's `Bridge` itself 1.1 us, the page diff and apply 5.8 us, the rest the pipe and the child's page encode. The interpreter does the same bridged call in at most 2.4 us (784 us / 328, the whole `dgBuild`), so a bridged call is 5 to 10x dearer through the pipe, and the loss is the memory sync, not the primitive. Shrinking the page below 256 bytes made it worse in a first run (64 bytes: 74 ms for `dgBuild`, at load 45, and a diff written to allocate a vector a page; the parent's diff has since been made allocation-free, and 64 was not re-measured). Cheaper syncs exist (the child reporting the ranges it wrote, so no whole-memory compare; sending only the argument blocks) and would perhaps reach 8 to 10 us a call (an estimate, not measured), still 3x the interpreter's. **A bridge over a pipe is only worth building for primitives too rare to port; the cost model says port every primitive a hot Program calls.**

## The rank

`c-spike rank 400` (load 11 to 23). Each workbench of `examples/gallery/gallery.json` is opened and played headless as `wb play` does, 400 instants at most, with a scripted input set; before each instant each part's `step` is lowered as `wb_run::Run::hook_call` gives it and run once on `LirEngine`, and `bridge_calls()` is read. The run itself stays on the tree walker. Stimulus (not a user's): FM Programs, a four-note chord on `keys` at 20 to 120 ms, released at 300 ms; the playground's `lp` part, `pick` of json, lisp, calc and logic at 40, 140, 240 and 340 ms; every slider with a literal range moved to 20%, 50% and 80% of it at 50, 100 and 150 ms; Lens Bench's event ports (`format`, `waves`, `focus`, ...) were not scripted (their record shapes are not in the docs I read), so only its two sliders drive it.

| Program | steps measured | steps that bridged | bridged calls | per step | primitives crossed (calls) |
|---|---|---|---|---|---|
| epidemic | 0 | 0 | 0 | 0 | none (never steps headless) |
| fields | 0 | 0 | 0 | 0 | none (never steps headless) |
| fm-synth (13 patches, audio, 256 samples a step) | 5,200 | 0 | 0 | 0 | none |
| lens-bench | 5 | 4 | 46 | 9.2 | `indexed` 38, `last` 8 |
| playground | 5 | 4 | 4,245 | 849 | `get` 1,929, `String.chars` 847, `String.units` 441, `reversed` 328, `chars` 219, `contains` 184, `endsWith` 82, `trim` 82, `trimStart` 44, `indexed` 34, `toF64` 16, `slice` 12, `join` 9, `split` 8, `repeat` 4, `show` 4, `words` 2 |

The primitives in the hooks' tables that no measured step crossed: `format` (fm-synth, lens-bench, playground), `show` (lens-bench). Ranked over all Programs by calls: `get` 1,929; `String.chars` 847; `String.units` 441; `reversed` 328; `chars` 219; `contains` 184; `endsWith` 82; `trim` 82; `indexed` 72; `trimStart` 44; `toF64` 16; `slice` 12; `join` 9; `last` 8; `split` 8; `repeat` 4; `show` 4; `words` 2 (the full table with the per-step maximum is in the raw output).

- **Audio needs none**: the FM Programs' hooks lower with only `format` in their table, and 5,200 steps crossed 0 times; this is the one workload where the child process is a clear win today (an audio block is 16 us against 670).
- **Port before the engine serves the playground**: `get`, `String.chars`, `String.units`, `reversed`, `chars`, `contains` (3,948 of 4,245 calls, 93%); with `endsWith` and `trim` 97%. At 849 crossings a step and 17 to 23 us each, the playground step costs about 15 to 20 ms of bridge on the child against about 2 ms of interpreter bridge today.
- **Port for Lens Bench and the optics port**: `indexed` (both), `last` (Lens Bench), and for building the optics `System` `split`, `get`, `trim`, `toF64`. Native versions of these five are the whole difference between the optics call at 5.7 ms and at 0.08 ms.
- **Not measured**: Epidemic and Fields have no `step` that ever runs headless (a demand clock, no ports, no params), so their bridge crossings are in their views and `text`, which this does not call; the Lens Bench event ports and the playground's `grammar`, `source`, `depth`, `fold` and `budget` events; steps in a composed run whose inputs come over a wire (the `hook_call` ports are the part's own queues before the instant's deliveries).

## What this does not show

- A resident session: the state kept in the child between steps, the canonical hash at a checkpoint, a rewind. Each call here starts a fresh region.
- Heap-valued arguments (the codec's writes go through the interpreter); `inout` state.
- The cost of a crash, a cancel (the heartbeat is dropped) or a trap's unwind in the child: a trap is a status and the parent reads the run block.
- Compile cache behavior, the `cc` dependency (the child engine needs a C compiler at run time, which the export does not, a Windows host, and `-ffp-contract=off`'s support in other compilers (`gcc` accepts it; MSVC has no equivalent flag).
- The other eight bench-math functions in C (they come out of the same V8 file; `sin`, `cos`, `exp` took one extraction script and no edits to the kernels).

## Reproduce

```sh
export CARGO_TARGET_DIR=<folder outside the repo> C_SPIKE_DIR=<scratch>
cargo build --release --offline --manifest-path scripts/c-spike/Cargo.toml
B=$CARGO_TARGET_DIR/release/c-spike
$B parity all; $B parity all -O0; $B parity all -O1; $B parity all --bounds
C_SPIKE_CC_EXTRA="-ffp-contract=on" $B parity all
C_SPIKE_MUTATE='if (left == 0)=>if (left == 1)' $B parity fm
$B time compile; $B time pipe; $B time step fm; $B time step fm --bounds; $B time step optics; $B time bridge
C_SPIKE_PAGE=256 $B time bridge; $B rank 400
cc -std=c11 -O2 -ffp-contract=off -Wno-comment -o <out> scripts/c-spike/c/goldens.c scripts/c-spike/c/bmath.c -lm && <out> crates/bench-math/tests/golden
```

## Raw output

First file (`parity`, `time pipe`, `time step`; load before each run in brackets):

```text
### c-spike parity all  [load: 12.94 17.28 12.74]
fm (cc -O2): 2334 calls compared (2122 ended in a trap), 0 bridged calls served, 283 MB of memory hashed
  trap kind 4: 2
  trap kind 7: 848
  trap kind 8: 636
  trap kind 9: 636
  value: 212
  memory differing only in NaN words (both a NaN, so equal under the canonical state hash): 0 calls, 0 words
  mismatches: 0
optics (cc -O2): 569 calls compared (515 ended in a trap), 67005 bridged calls served, 66 MB of memory hashed
  trap kind 7: 206
  trap kind 8: 156
  trap kind 9: 153
  value: 54
  memory differing only in NaN words (both a NaN, so equal under the canonical state hash): 14 calls, 157 words
  mismatches: 0
### c-spike parity all -O0  [load: 12.54 17.12 12.72]
fm (cc -O0): 2334 calls compared (2122 ended in a trap), 0 bridged calls served, 283 MB of memory hashed
  trap kind 4: 2
  trap kind 7: 848
  trap kind 8: 636
  trap kind 9: 636
  value: 212
  memory differing only in NaN words (both a NaN, so equal under the canonical state hash): 0 calls, 0 words
  mismatches: 0
optics (cc -O0): 569 calls compared (515 ended in a trap), 67005 bridged calls served, 66 MB of memory hashed
  trap kind 7: 206
  trap kind 8: 156
  trap kind 9: 153
  value: 54
  memory differing only in NaN words (both a NaN, so equal under the canonical state hash): 0 calls, 0 words
  mismatches: 0
### c-spike parity all -O1  [load: 12.54 17.12 12.72]
fm (cc -O1): 2334 calls compared (2122 ended in a trap), 0 bridged calls served, 283 MB of memory hashed
  trap kind 4: 2
  trap kind 7: 848
  trap kind 8: 636
  trap kind 9: 636
  value: 212
  memory differing only in NaN words (both a NaN, so equal under the canonical state hash): 0 calls, 0 words
  mismatches: 0
optics (cc -O1): 569 calls compared (515 ended in a trap), 67005 bridged calls served, 66 MB of memory hashed
  trap kind 7: 206
  trap kind 8: 156
  trap kind 9: 153
  value: 54
  memory differing only in NaN words (both a NaN, so equal under the canonical state hash): 14 calls, 157 words
  mismatches: 0
### c-spike parity all --bounds  [load: 11.94 16.92 12.67]
fm (cc -O2, bounds-checked): 2334 calls compared (2122 ended in a trap), 0 bridged calls served, 283 MB of memory hashed
  trap kind 4: 2
  trap kind 7: 848
  trap kind 8: 636
  trap kind 9: 636
  value: 212
  memory differing only in NaN words (both a NaN, so equal under the canonical state hash): 0 calls, 0 words
  mismatches: 0
optics (cc -O2, bounds-checked): 569 calls compared (515 ended in a trap), 67005 bridged calls served, 66 MB of memory hashed
  trap kind 7: 206
  trap kind 8: 156
  trap kind 9: 153
  value: 54
  memory differing only in NaN words (both a NaN, so equal under the canonical state hash): 14 calls, 157 words
  mismatches: 0
### c-spike time pipe  [load: 11.30 16.70 12.62]
| payload | median | p99 | max |
|---|---|---|---|
| 8 bytes | 5.0 us | 8.8 us | 36 us |
| 256 bytes | 6.3 us | 16.1 us | 96 us |
| 4096 bytes | 7.1 us | 23.2 us | 148 us |
| 65536 bytes | 30.0 us | 72.1 us | 125 us |
### c-spike time step fm  [load: 11.30 16.70 12.62]
fm, cc -O2
| call | LIR interpreter | C child, the entry call less waiting on callbacks | C child, whole round trip | callbacks |
|---|---|---|---|---|
| voice, 0 samples (the call alone) | 18.2 us | 0.0 us | 6.8 us | 0 |
| voice, 128 samples (an audio block at 44.1 kHz: 2.9 ms) | 669.5 us | 8.0 us | 16.5 us | 0 |
| voice, 441 samples (10 ms) | 2.41 ms | 32.0 us | 43.4 us | 0 |
| voice, 44100 samples (1 s) | 228.93 ms | 2.99 ms | 3.05 ms | 0 |
### c-spike time step fm --bounds  [load: 11.20 16.59 12.60]
fm, cc -O2, every access bounds-checked
| call | LIR interpreter | C child, the entry call less waiting on callbacks | C child, whole round trip | callbacks |
|---|---|---|---|---|
| voice, 0 samples (the call alone) | 17.4 us | 0.0 us | 17.8 us | 0 |
| voice, 128 samples (an audio block at 44.1 kHz: 2.9 ms) | 652.2 us | 8.0 us | 17.3 us | 0 |
| voice, 441 samples (10 ms) | 2.65 ms | 45.0 us | 77.1 us | 0 |
| voice, 44100 samples (1 s) | 219.34 ms | 2.79 ms | 2.84 ms | 0 |
### c-spike time step fm -O1  [load: 12.70 16.82 12.70]
fm, cc -O1
| call | LIR interpreter | C child, the entry call less waiting on callbacks | C child, whole round trip | callbacks |
|---|---|---|---|---|
| voice, 0 samples (the call alone) | 18.2 us | 0.0 us | 9.3 us | 0 |
| voice, 128 samples (an audio block at 44.1 kHz: 2.9 ms) | 657.6 us | 7.0 us | 15.6 us | 0 |
| voice, 441 samples (10 ms) | 2.21 ms | 24.0 us | 35.8 us | 0 |
| voice, 44100 samples (1 s) | 215.70 ms | 2.50 ms | 2.54 ms | 0 |
### c-spike time step optics  [load: 12.08 16.62 12.66]
optics, cc -O2
| call | LIR interpreter | C child, the entry call less waiting on callbacks | C child, whole round trip | callbacks |
|---|---|---|---|---|
| bridgeNone (the call alone) | 3.8 us | 0.0 us | 7.0 us | 0 |
| dgSpot(7, 0.15) | 5.30 ms | 75.0 us | 5.73 ms | 328 |
| dgRaw(17, 0.1) | 1.23 ms | 20.0 us | 5.68 ms | 328 |
```

Second file (`time compile`, `time bridge` at three page sizes, `rank 400`; the per-part port lines are left out):

```text
### c-spike time compile  [load before: 11.14 16.27 12.58]
| step | fm | optics |
|---|---|---|
| LIR | 20 funcs, 905 LIR statements | 56 funcs, 2999 LIR statements |
| C emitted | 76 KB (33 KB of it the functions) | 178 KB (120 KB of it the functions) |
| front end: check, bench-ir, LIR, passes (ms, median of 5) | 1.0 | 2.1 |
| emit the C (ms, median of 5) | 0.3 | 0.8 |
| `cc -std=c11 -O0 -ffp-contract=off` (ms, median of 5) | 82 (min 79) | 101 (min 96) |
| `cc -std=c11 -O1 -ffp-contract=off` (ms, median of 5) | 189 (min 181) | 297 (min 289) |
| `cc -std=c11 -O2 -ffp-contract=off` (ms, median of 5) | 230 (min 229) | 353 (min 340) |
| `cc -O2` of `int main(void){return 0;}` (ms, median of 5) | 53 | same |
[load after: 11.56 16.18 12.59]
### C_SPIKE_PAGE=4096
### c-spike time bridge  [load before: 11.56 16.18 12.59]
| call | LIR interpreter | C child, round trip | callbacks | bytes up | bytes down | parent: the bridge | parent: pages and diff |
|---|---|---|---|---|---|---|---|
| bridgeNone | 3.5 us | 6.7 us | 0 | 0 | 0 | 0.0 us | 0.0 us |
| bridgeOne | 7.8 us | 29.8 us | 1 | 4140 | 12344 | 4.1 us | 9.4 us |
| dgBuild | 784.1 us | 5.44 ms | 328 | 2292152 | 2628848 | 345.8 us | 1.91 ms |
[load after: 11.56 16.18 12.59]
### C_SPIKE_PAGE=1024
### c-spike time bridge  [load before: 11.56 16.18 12.59]
| call | LIR interpreter | C child, round trip | callbacks | bytes up | bytes down | parent: the bridge | parent: pages and diff |
|---|---|---|---|---|---|---|---|
| bridgeNone | 3.8 us | 7.5 us | 0 | 0 | 0 | 0.0 us | 0.0 us |
| bridgeOne | 8.7 us | 26.7 us | 1 | 4164 | 3128 | 3.8 us | 8.8 us |
| dgBuild | 777.4 us | 4.76 ms | 328 | 839000 | 873248 | 352.1 us | 1.67 ms |
[load after: 11.19 16.03 12.56]
### C_SPIKE_PAGE=256
### c-spike time bridge  [load before: 11.19 16.03 12.56]
| call | LIR interpreter | C child, round trip | callbacks | bytes up | bytes down | parent: the bridge | parent: pages and diff |
|---|---|---|---|---|---|---|---|
| bridgeNone | 3.7 us | 7.5 us | 0 | 0 | 0 | 0.0 us | 0.0 us |
| bridgeOne | 8.6 us | 25.1 us | 1 | 4260 | 1088 | 3.8 us | 9.4 us |
| dgBuild | 753.6 us | 4.28 ms | 328 | 262856 | 259976 | 315.0 us | 1.64 ms |
[load after: 11.19 16.03 12.56]
### c-spike rank 400  [load before: 11.19 16.03 12.56]
| Program | steps measured | steps that bridged | bridged calls | per step | primitives crossed (calls) | in the hooks' table, never crossed |
|---|---|---|---|---|---|---|
| epidemic | 0 | 0 | 0 | 0.00 | none | none |
| fields | 0 | 0 | 0 | 0.00 | none | none |
| fm-synth | 5200 | 0 | 0 | 0.00 | none | format |
| lens-bench | 5 | 4 | 46 | 9.20 | indexed 38, last 8 | format, show |
| playground | 5 | 4 | 4245 | 849.00 | get 1929, String.chars 847, String.units 441, reversed 328, chars 219, contains 184, endsWith 82, trim 82, trimStart 44, indexed 34, toF64 16, slice 12, join 9, split 8, repeat 4, show 4, words 2 | format |

Rank, all gallery Programs together (5210 measured part-steps):
| rank | primitive | calls | most calls a step, in the Program that crosses it most | Programs that cross it |
|---|---|---|---|---|
| 1 | `get` | 1929 | 385.8 | playground |
| 2 | `String.chars` | 847 | 169.4 | playground |
| 3 | `String.units` | 441 | 88.2 | playground |
| 4 | `reversed` | 328 | 65.6 | playground |
| 5 | `chars` | 219 | 43.8 | playground |
| 6 | `contains` | 184 | 36.8 | playground |
| 7 | `endsWith` | 82 | 16.4 | playground |
| 8 | `trim` | 82 | 16.4 | playground |
| 9 | `indexed` | 72 | 7.6 | lens-bench, playground |
| 10 | `trimStart` | 44 | 8.8 | playground |
| 11 | `toF64` | 16 | 3.2 | playground |
| 12 | `slice` | 12 | 2.4 | playground |
| 13 | `join` | 9 | 1.8 | playground |
| 14 | `last` | 8 | 1.6 | lens-bench |
| 15 | `split` | 8 | 1.6 | playground |
| 16 | `repeat` | 4 | 0.8 | playground |
| 17 | `show` | 4 | 0.8 | playground |
| 18 | `words` | 2 | 0.4 | playground |
[load after: 23.63 19.23 14.00]
```
