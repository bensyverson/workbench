# Findings: what compiled FM spends besides `sin`

*2026-12-06, session 59, leaf `YndkFZ` (fmspike59), under `ft80ld` ("Optimizing compiled Bench: primitives first, then passes"). A spike: it builds no pass. On `42ed78b9`. It follows [the re-profile](2026-12-06-compiled-bench-reprofile.md), answer (d): with `sin` replaced, compiled FM took about 2x JavaScript's time, and most of the gap had no measured cause.*

## The short version

**The uniqueness tests' copy paths are the gap. Without them compiled FM runs at JavaScript's speed.** Leaving the 11 inline uniqueness tests out of `voice` takes `fm-N` (FM with `sin` replaced) from 34.0 to 15.8 ns a sample: a median of 0.44 to 0.47 of base in two runs, 0.33 to 0.77 by round. It takes `fm.bench` from 73.0 to 54.8 ns, 0.73 to 0.76 of base. JavaScript in the same session took 16.2 to 19.2 ns (`fm-N.js`) and 52.2 to 69.0 ns (`fm.js`). The test itself costs little. Keeping the test and trapping where it would copy saves nearly as much (0.44 and 0.76). What costs is the copy code on the never-taken branch. V8 inlines `rt_unique_<h>` (an allocation and a `memory.copy`) into the loop and then keeps the loop's values on the stack instead of in registers (section "What V8 makes of it").

**Nothing else on the list is visible while those tests stand.** Taken one at a time against base, index checks, `int` widening, checked `int` arithmetic, overflow traps, ticks and the samples push each read 0.93 to 1.05 of base, within the noise. Index checks read *slower* in one run (1.03 to 1.14). **Once the tests are gone, two of them show:** ticks (with `enter` and `leave`) cost 0.81 to 0.86 of the test-free `fm-N`, and index checks 0.87 to 0.88. Everything left out together brings `fm-N` to 10.6 ns, below JavaScript's 16 to 19. On `fm.bench` the same leftovers are 0.90 of the test-free time (median), within its noise, because `sin` dominates.

One leaf pays: uniqueness tests out of loops that cannot share their lists (the `tasks:` block). Ticks and index checks are parked, each with the condition that would bring it back (section "Passed over").

## Setup

All runs are on this worktree, 18 cores, with other agents building Rust. **Every wall time carries the `uptime` load average (1 minute) of its round.** Compare ratios within one run only.

```sh
cargo build --release -p wb-cli
cargo build --release --target wasm32-unknown-unknown --manifest-path scripts/interp-speed/wasm-runner/Cargo.toml --target-dir target/interp-speed
node scripts/peg-profile/fm-variants.mjs <fm>                 # fm-N.bench, fm-NL.bench, fm-N.js
git apply scripts/lir-counts/fm-experiment.patch
cargo build --release --target wasm32-unknown-unknown --manifest-path scripts/interp-speed/wasm-runner/Cargo.toml --target-dir target/interp-speed-exp
git apply -R scripts/lir-counts/fm-experiment.patch           # reverted at once; never committed
```

`fm-experiment.patch` adds `EXPERIMENT` bits to bench-lir, set through the runner's `set_strip` (scripts/lir-counts/README.md):

| Bit | What it leaves out | Sites in `voice` |
|---|---|---|
| 1 | each index check: the length load, the compare and the `trap_if index` | 14 (13 in the operator step) |
| 2 | each inline uniqueness test: the count load, the compare and the `if` whose other arm calls `rt_unique_<h>` | 11 (5 in the operator step, 1 in the push) |
| 32 | the copy only: the test stays and traps where it would copy | 11 |
| 4 | the widening of an `int` comparison: two `int`s of one signedness are compared in `i32` | `k >= 0` |
| 8 | checked `int` `+ - *`: done in `i32`, unchecked | `k + 1`, `k - 1` |
| 16 | the widening only: `+ -` in `i32` with a sign-bit overflow check | `k + 1`, `k - 1` |

Two existing settings complete the list: `STRIP=1` drops the arithmetic traps and keeps the widening, and `STRIP=2` drops the budget (ticks, `enter`/`leave`, charges). The samples push is the source variant `fm-NL` (counted instead of pushed). The site counts come from `EXP=<bits> node scripts/lir-counts/exp-hits.mjs <fm>/fm-N.bench voice '[220.0, 2.0, 44100.0]'`. Every setting's result equals base's in every round (`fm-N`: sum 124401.60925372376 at 20 s, `fm`: 9.877282245251804). The lowering bits are visible with `WB_EXP=<bits> target/release/wb bench lir <file> voice`. The patched `wb`'s LIR showed `i32.ges l24, 0` for bit 4 and the xor-and check for bit 16.

Timing: `node scripts/lir-counts/fm-rounds.mjs <rounds> 20.0 <label>=<file>:<EXP>:<STRIP>[:<node flags>] ...`. It runs `time-exp.mjs` in steady state (`--no-liftoff`), 0.01 s against 20 s at 44.1 kHz (441 against 882,000 samples), 7 samples, each setting in its own process. The order rotates each round. Ratios are within a round, to the first setting listed for that file; a cell below is the median ratio, with the range in brackets.

## Each candidate alone, against base

| Candidate | `fm-N` run 1 (20:49 to 20:51, load 2.6 to 8.0, 7 rounds) | `fm-N` run 2 (20:52 to 20:55, 7 rounds; rounds 4 to 6 hit by a spike to 17 to 30) | `fm.bench` run 3 (20:57 to 20:59, load 5.2 to 9.4, 7 rounds) |
|---|---|---|---|
| base | 34.0 ns | 40.4 ns | 73.0 ns |
| uniqueness tests out (2) | **0.47** [0.40 to 0.77] | **0.44** [0.33 to 0.56] | **0.74** [0.73 to 0.76] |
| copy out, test kept (32) | | **0.44** [0.31 to 0.60] | **0.76** [0.75 to 0.87] |
| index checks out (1) | 1.05 [1.03 to 1.14] | 0.97 [spike-hit] | 1.03 [0.91 to 1.13] |
| `int` compares in `i32` (4) | 0.99 [0.88 to 1.51] | | 0.99 [0.88 to 1.26] |
| `int` arithmetic in `i32`, unchecked (8) | 0.98 [0.88 to 1.08] | | 1.00 [0.88 to 1.28] |
| `int` arithmetic in `i32`, sign-bit check (16) | 0.98 [0.82 to 1.03] | | 1.00 [0.86 to 1.12] |
| overflow traps out (`STRIP=1`) | 1.01 [0.90 to 1.05] | | 1.01 [0.90 to 1.29] |
| ticks and depth out (`STRIP=2`) | 0.93 [0.81 to 1.07] | 1.01 [spike-hit] | 0.97 [0.83 to 1.15] |
| samples push out (`fm-NL` against `fm-N`) | | 1.00 (43.7 against 40.4 ns, medians) | |
| all of it (bits 1, 2, 4, 8 and `STRIP=3`, on `fm-NL`) | | **0.28** [0.23 to 0.52] (11.3 ns) | **0.69** [0.68 to 0.72] (51.8 ns) |

Run 1's "NL" column timed `fm-N.bench` by mistake and is not read. Run 2's `fm-NL` row repeats it.

JavaScript, same session (`node scripts/peg-profile/fm-js.mjs <fm>/fm-N.js 5`, 20:59, load 5.3): `fm.js` 52.2 to 69.0 ns (median 54.5), `fm-N.js` 16.2 to 19.2 ns (median 16.8). So without its uniqueness tests compiled FM is at JavaScript's time on both workloads: `fm-N` 15.8 to 18.0 ns against 16.8, `fm` 54.8 against 54.5. The re-profile's 1.25x for `sin` and about 2x for the rest become about 1.25x and 1.0x.

**The share of FM's non-`sin` time** (taking `fm-N`'s base, 34 to 40 ns, as that time): the uniqueness tests' copy paths are 53 to 56% (18.2 to 22.4 ns a sample). On `fm.bench` they save the same 18.2 ns. Everything else listed is about 6 ns together on `fm-N` (the "all" row against the uniqueness row, 11.3 against 18.0), about 15 to 20%. While the tests stand, none of it is separately visible.

## Each candidate once the uniqueness tests are gone

Each setting below includes bit 2. Run 5: 21:01 to 21:03, load 5.6 to 14.3 (round 1 at 12 to 14). Run 6: 21:03 to 21:05, load 4.5 to 13.5 (round 6 hit by a spike to 13.5). Run 7: 21:05 to 21:07, load 7.1 to 9.9. Each has 7 rounds. Run 6 times the reference twice (`u2`), which measures the method's noise: 1.03 [0.44 to 1.53] by round, 18.1 against 17.5 ns by median.

| On top of "tests out" | `fm-N` run 5 | `fm-N` run 6 | `fm.bench` run 7 |
|---|---|---|---|
| reference (tests out) | 17.2 ns (min 16.2) | 18.1 ns (min 16.1) | 63.4 ns (min 54.7) |
| the reference again | | 1.03 [0.44 to 1.53] | 1.00 [0.73 to 1.23] |
| index checks out | **0.87** [0.65 to 0.98] | **0.88** [0.62 to 0.93] | 0.98 [0.94 to 1.04] |
| ticks and depth out | **0.81** [0.64 to 0.87] | **0.86** [0.35 to 1.27] | 0.96 [0.71 to 1.07] |
| `int` compares in `i32` | 0.98 [0.72 to 1.07] | 1.02 [0.94 to 1.23] | |
| `int` arithmetic in `i32`, unchecked | 0.93 [0.72 to 1.00] | 0.99 [0.90 to 1.28] | 1.00 [0.95 to 1.08] |
| `int` arithmetic in `i32`, sign-bit check | 0.96 [0.77 to 1.03] | | |
| overflow traps out | 0.93 [0.74 to 1.13] | 1.07 [0.43 to 1.74] | |
| samples push out (`fm-NL`) | 16.2 against 17.2 ns (medians), 15.2 against 16.2 (minimums) | | |
| all of it | **0.67** [0.59 to 0.72] | **0.73** [0.62 to 0.92] | 0.90 [0.65 to 1.05] |

Ticks and index checks are below 0.93 in every round of run 5, and in every round of run 6 up to its spike (run 6, rounds 1 to 5: index checks 0.87 to 0.93, ticks 0.76 to 1.11). The `int` settings and the push stay inside the reference's own spread.

## What V8 makes of it

The setup was the same, then `EXP=<0|2> node --no-liftoff --print-wasm-code scripts/lir-counts/exp-hits.mjs <fm>/fm-N.bench voice '[220.0, 0.1, 44100.0]'`, cut to `voice#0` (ARM64, TurboFan). `--print-wasm-code-function-index` did not filter: the whole runner prints, about 2.1 million lines.

- Base: `voice` is 3,420 instructions, with 753 stack-slot accesses (`[sp, #…]`). V8 has inlined `stepEnv` and most of the `rt_unique_<h>` copies. The listing names `wasm::memory_copy` 11 times, against 6 without the tests. Each inlined copy is an allocation through the code-pointer table, a call to `wasm::memory_copy`, and the count fixups. On the hot path the loop's values live in stack slots and are reloaded after every merge: the memory base (`ldr x8, [sp, #216]`), the run block (`[sp, #248]`), `k` (`[sp, #152]`), `mix` (`[sp, #176]`), the phase (`str d2, [sp, #224]` then reloaded), and the six `Env` fields around `stepEnv`.
- Uniqueness tests out: 3,111 instructions, 620 stack accesses, and the operator step's straight-line path has none. `mix` stays in `d5`, `k` in `x28`, the memory base in `x6`. What remains on that path is the index checks (`ldr w, [x, #4]; cmp; b.ls`), the `k - 1` range check (`cmp; ccmp`), and the six loads of `ops[k]` of which one is used. V8 keeps those loads: a load may trap, so V8 does not drop it as dead code. That is variant `P` of the re-profile.
- With `--no-wasm-inlining` (run 4, 21:00, load 16.9 to 20.4, every round spike-hit, so read only as a direction): base 1.16 of inlined base, tests out 0.81, copy out with the test kept 0.86. With `stepEnv` no longer inlined, the step has a call again, and removing the tests saves about 20% instead of 55%. This is why `fm.bench` saves less in ratio (0.74): `sin` is an import call in every step. It still saves the same 18 ns, because the inlined copy code and its merges remain the larger cost.

This explains why index checks read slower when left out of base: with the copy paths there, register allocation decides the time, and fewer instructions can lay out worse. That is an inference from the listing. It was not measured.

## Passed over

Each with its figure, and what would un-park it.

- **Ticks and depth in a register, or one charge per straight-line block** (the step pays two ticks and an `enter`/`leave` around the inlined `stepEnv`): 0.81 to 0.86 of the test-free `fm-N`, 0.96 of the test-free `fm.bench`. The re-profile's condition was "over 10% steady state". It is met only on the synthetic `fm-N`, and only after the uniqueness leaf. *Un-park* when, after that leaf, `fm-rounds.mjs` shows `STRIP=2` under 0.90 on `fm.bench` or on a stage 2 leg's hooks.
- **Index checks: one check per list and index in a step instead of 13** (`turns[k]` is checked five times): 0.87 to 0.88 of the test-free `fm-N`, 0.98 of `fm.bench`. *Un-park* on the same condition, with bit 1.
- **`int` operations in `i32` instead of widened to `i64`** (comparisons, and `+ -` with a sign-bit check): 0.93 to 1.07, within the reference's own spread, in both orders. *Un-park* for a workload whose inner loop is integer arithmetic (a hash, a cellular automaton), if bit 16 shows over 10% there.
- **Overflow traps** (`STRIP=1`): 0.93 to 1.07, the same.
- **The samples push**: 1.00 against base, and about 6% (one ns) once the tests are gone, inside the noise. The re-profile's 4 to 11% came from one run at load 16.
- **Dead field loads of a list item** (`ops[k]` reads six fields and uses one; V8 keeps the loads): not timed apart. Variant `P` of the re-profile was within its noise.
- **Keeping the tests but making the copy a call V8 does not inline**: wasm cannot ask for that. With inlining off (run 4, spike-hit), the copy as a plain call on the cold path still read 1.16 against 0.86 with the copy trapped. Hoisting is the fix at the source.

## The leaves

For the integrator to import under `ft80ld` (not imported by this leaf).

```yaml
tasks:
  - title: "bench-lir: no uniqueness test inside a loop that cannot share the list it writes"
    ref: unique-hoist
    desc: |
      Why: compiled FM spends half its non-`sin` time on copy paths that never run. Each in-place write to a list item (`turns[k] += …`, `stepEnv(&envs[k])`, `outs[k] = y`) is preceded by an inline uniqueness test whose other arm calls `rt_unique_<h>`. V8 inlines that copy (an allocation and a `memory.copy`) into the loop and then keeps the loop's values on the stack. Leaving the 11 tests out of `voice` (scripts/lir-counts/fm-experiment.patch, bit 2) takes `fm-N` from 34.0 to 15.8 ns a sample (a median of 0.44 to 0.47 of base in two runs) and `fm.bench` from 73.0 to 54.8 (0.73 to 0.76): JavaScript's own time (16.8 and 54.5 ns, same session). Keeping the tests and trapping instead of copying saves nearly as much (0.44 and 0.76), so the copy code in the loop is the cost, not the test. Evidence, commands and load: project/2026-12-06-fm-generated-code-costs.md. It serves any workbench that steps a list in place in a loop, not only FM: a particle system's positions, a cellular automaton's grid, a sequencer's voices.

      What: inside a loop, a list local that the loop body cannot share (no `dup` of it, never passed by value, never stored into another value, written only through its own uniqueness results) needs at most one uniqueness test per loop entry. The tests inside the loop go. The builder chooses how: hoist the test before the loop, or version the loop on one test at entry (test the count once: a fast copy of the loop without tests when unique, the loop as today otherwise), or peel the first pass.

      Already decided: [decide.budgets] counts are exact and held to bench-eval. If a copy charges cells or allocates, a test hoisted above a loop that runs zero times would charge where bench-eval does not. Versioning or peeling avoids that; hoisting must prove the loop writes. inline-rc is the pass that expands `unique` today (crates/bench-lir/src/inline_rc.rs); the borrow rules (`0b30393d`) say what a callee may do with a borrowed list.

      > Correction (rev60b, 2026-12-06): the premise above was wrong. A copy-on-write copy charges no cells and no steps (`rt_unique_<h>` has no `Charge`; bench-eval counts none), so a test hoisted above a loop that runs zero times changes no count. `unique-loops` (commit `5ee8dfcc`) hoists without proving the loop writes; the only difference is one more copy on the copies counter when a shared list meets a loop that never writes it. Versioning was measured and passed over (crates/bench-lir/README.md, Decisions).

      Seams: crates/bench-lir/src/pass.rs (a pass in the default pipeline, before or inside inline-rc), crates/bench-lir/src/inline_rc.rs, tests in crates/bench-lir/tests/it/. Keep out of crates/bench-lir/src/lower/map_fn.rs and maps.rs while maps59's leaf is open.

      Risks: a list shared through a value the loop builds (`let snapshot = turns` inside the loop) must keep its tests. Add a test where the loop shares the list on its second pass and the copy must happen there. A status call in the loop that traps leaves no half-copied state: the trap returns at once.

      Out of scope: ticks and index checks (parked in the findings doc, with their un-park condition); the copy's own speed.

      Tier: Opus (the ownership proof, and budget counts exact on a zero-trip loop).
    criteria:
      - "`wb bench lir scripts/interp-speed/fm.bench voice` shows no uniqueness test (no rt_unique_ call) inside the operator loop, and scripts/lir-counts on fm.bench agrees with LirEngine"
      - "`node scripts/lir-counts/fm-rounds.mjs 7 20.0` (or time.mjs --only fm) shows fm-N at 0.60 of today's time or less and fm.bench at 0.80 or less, interleaved with a build of main, with uptime recorded"
      - "Tests cover a loop that shares the list (the copy still happens, at the same pass), a zero-trip loop (counts equal bench-eval's), a list passed borrowed to a call in the loop, and a cut budget; the parity harness, the pass runner's corpus sweep, the ports and the 200 fast progen seeds pass"
      - "After it lands, the same fm-rounds run with bits 1 and STRIP=2 on top is recorded in the leaf's note, to decide the parked tick and index-check leaves"
```
