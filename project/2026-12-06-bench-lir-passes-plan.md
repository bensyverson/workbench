# Plan: the first optimization passes for compiled Bench

*2026-12-06, session 58, leaf `FqoENH` (passes58), under `ft80ld` ("Optimizing compiled Bench: primitives first, then passes"). A plan; no pass is built. Inputs: [the compiler-toolkit study](2026-12-06-compiler-toolkit-study.md) (its leaf list and the results of leaves `hRb0Jg`, `UGO1tU`, `3C9XR8`), [bench-lir's README](../crates/bench-lir/README.md) (Passes, Decisions), the backlog entry "optimizing compiled Bench".*

## The short version

**Reference counting is about half of compiled PEG's time, and most of that is the cost of calling the runtime, not of counting.** With every `dup` and `drop` left out of the module (an upper bound: nothing is freed), compiled PEG runs in 0.52 to 0.53 of its time a statement; with only their fast paths inlined (change the count in place, call the runtime only to free), in 0.68 to 0.69. The brief's starting figure, "reference counting ~15%", came from a profile that included the compile and did not show `rt_dup` at all; the remaining bridge is about 3%, not 10% (section "What the brief's figures got wrong").

Two passes, in this order, then a re-profile:

1. **`inline-rc`: the fast paths of `dup`, `drop` and `unique` inline in the LIR** (a LIR pass before `reuse-locals`). Measured with a throwaway encoder patch: PEG 0.68 to 0.69 of its time a statement (24.1 to 16.6 µs, and 30.9 to 21.0 µs, two runs), from 1.85x JavaScript to about 1.3x; FM's `voice` 0.82 of its time from the `unique` part alone (113 to 93 ns a sample, two runs), from 2.42x JavaScript to about 2.0x.
2. **Borrowing where the owner outlives the use, in `lower/own.rs`** (the dup/drop pairing the leaf names), together with not dropping the slot an `inout` call moved out. What is left to win after pass 1: at most 22 to 25% of PEG's time (pass 1 against no counting at all); the counts name the shapes: 947 of 2,809 drops a statement are of null (the `inout` write-back), and 1,802 dups a statement are of values whose owner is still alive (a `match` on a parameter, a `for` item, payloads of a borrowed subject). Expected: a part of that bound, measured by the counts it removes.
3. **Re-profile and detail the next passes** (a spike). After pass 1 the generated code's next costs are map lookups (`map_find_8`, `map_find_9`, `map_index_8`, `str_eq`: about 12% of all samples, a quarter of the generated module's) and `parseExpr`'s own body (15%); FM's next is `sin` (a primitive, 34 to 36% of FM's samples).

Passed over, each with its number (section "Passed over"): constant folding, copy propagation and dead locals (no profile can name them and V8's optimizing tier should do them itself, not measured; 17% of PEG's LIR statements are moves), hoisting a loop-invariant key's hash (PEG has no loop-invariant key; the repeated hashing is one key looked up 4.8 times a rule call, and `str_hash` is 0.6% of samples), reusing the list built per literal test (`hof_map` under 0.5%), inlining small functions (`stepEnv` 2.9% of FM), the stage 2 legs' hooks (not reachable compiled yet).

## The evidence

All on this worktree at `459c2ba1`, 18 cores, other agents building. Load averages are `uptime`'s, printed by each run. Timings are compiled (`--engine wasm` in the interp-speed wasm runner, node's V8), per statement parsed (PEG: the difference of the medians at 20 and 400 statements) or per sample (FM: 0.01 s and 2 s at 44.1 kHz), as `time.mjs` measures. Counts are from the LIR interpreter, which runs the same lowered program the encoder encodes.

Setup, once: `node scripts/peg-profile/variants.mjs <dir>` (the PEG port with its driver, and its arguments at each size); the wasm runner and `wb` built as `scripts/interp-speed/README.md` says; `scripts/lir-counts` built as its README says (new, this leaf).

### Where the time is

| Workload | JS warm | compiled | ratio | load |
|---|---:|---:|---:|---:|
| PEG, a statement | 12.82 µs | 23.76 µs | 1.85x | 9.9 |
| FM `voice`, a sample | 49.0 ns | 118.5 ns | 2.42x | 9.9 |

`node scripts/interp-speed/time.mjs --only peg --samples 5 --skip-interp` and `--only fm`, 18:42. Results equal to JS's (PEG 9,801 nodes, 76,988 steps, 2,600 memo hits; FM 88,200 samples, the sum equal to 13 digits).

**PEG's V8 profile** (`node --cpu-prof --cpu-prof-interval 50 --cpu-prof-dir <prof> scripts/lir-counts/time-exp.mjs <dir>/peg-base.bench pegWork @<dir>/args-800.json @<dir>/args-800.json 800 800 --samples 5`, then `node scripts/peg-profile/cpuprof-groups.mjs <prof>/*.cpuprofile 30`; 800 statements so the per-statement work outweighs the driver's fixed work; taken on the experiment runner below with no bits set, whose only difference from the product's is four unused locals in each function; load 14, 18:41): generated module 60.8%, front end and compile 22.3%, other 14.1%, bridge 2.8%. Top functions: `parseExpr#12` 12.0%, **`rt_drop` 11.3%, `rt_release` 9.3%**, `map_find_8` 4.0%, `map_find_9` 2.8%, `rt_alloc_raw` 2.1%, `map_index_8` 2.0%, `str_eq` 1.7%, `truncate#31` 1.3%; `str_hash` 0.6%, `nodeCount#10` 0.5%. `rt_dup` does not appear at all, though it runs 1,802 times a statement (below); the likely reason, not checked, is that V8 inlines it (a null test, a load, a test, a store) so its cost lands in its callers' self time. So `rt_drop` and `rt_release` alone are a third of the generated module's samples.

**FM's V8 profile** (the same command on `scripts/interp-speed/fm.bench voice '[220.0, 0.01, 44100.0]' '[220.0, 20.0, 44100.0]' 441 882000`, load 45.5, 18:36): `voice#0` 39.6%, bench-math's `sin` 20.0% plus `rem_pio2` 14.1% plus the import's wrapper 2.2%, **`rt_unique_2` 5.9%, `rt_unique_1` 1.5%**, `stepEnv#4` 2.9%. FM makes no `dup` or `drop` at all.

### What the generated code does, counted

`target/lir-counts/release/lir-counts <dir>/peg-base.bench pegWork @<dir>/args-400.json --per 400 --top 40` (the instrumented run agrees with `LirEngine` on value and counts; per statement):

| | a statement |
|---|---:|
| `dup` (all of counted blocks: none null, none immortal) | 1,802.5 |
| `drop` | 2,809.3 |
| of which given **null** | **947.0** (34%) |
| `rt_release` (from `rt_drop` and the child walks) | 3,056.3 |
| `rt_free` (blocks freed) | 360.4 |
| `rt_alloc` | 357.6 |
| `unique` | 244.5 |
| `parseExpr` calls | 192.5 |

So 87% of drops never free anything: they are a null test or a decrement, behind two calls (`rt_drop` calls `rt_release`, which checks null, the count 0 of a constant, and the count above 1; then `rt_drop` reads the pending stack's length from the run block). The counts are linear: at 800 statements every figure doubles (`... @<dir>/args-800.json`: 1,442,612 dups, 2,248,932 drops, 758,398 of null).

The shapes behind them (the same run's "hottest sites" and "by what made the value"; the LIR text from `target/release/wb bench lir <dir>/peg-base.bench parseExpr`):

- **The `inout` write-back drops a slot the call moved out.** A recursive `parseExpr(..., &st, &kids)` moves `st`'s three counted fields and `kids` out of their slots (each slot then set to 0), calls, then reads each slot's old value, stores the result and drops the old value: always null. Four sites of 75.5 and four of 48.5 a statement, 947 in all.
- **A `match` on a parameter takes a count of it**: `dup l0` (the `Expr` box `e`) at every `parseExpr` call, 192.5 a statement, dropped on every way out of the `match`. The parameter is borrowed for the whole call and never written, so the count buys nothing.
- **A `for` item takes a count**: `dup` of the item loaded from the list the loop already holds (`load +12`, 75.5 a statement at one site), dropped at the end of each pass.
- **The `.ref` arm counts its payload and its temporaries**: binding `name` from the borrowed subject dups it; the key of `st.stats[name] = ...` is dup'd; `before.with(calls: ...)` dups the record's string, and the new record is stored into the map with one more dup and then dropped at the scope's end, where a move on its last use would do. Five `dup` sites of 52 a statement; `statOf` dups its `name` parameter twice a call (97.5 each).

FM (`target/lir-counts/release/lir-counts scripts/interp-speed/fm.bench voice '[220.0, 0.1, 44100.0]' --per 4410`): per sample, 21 `unique` calls (13 on `[f64]`: `outs[k] = y`, `turns[k] += step[k]`, `turns[k] -= floor(turns[k])`; 8 on `[Env]`: `stepEnv(&envs[k])`), 4 `stepEnv` calls, no `dup`, `drop` or `alloc`.

### Sizing the passes before building them

[`scripts/lir-counts/rc-experiment.patch`](../scripts/lir-counts/rc-experiment.patch), applied, built into its own target dir and reverted (never committed; the commands are in [its README](../scripts/lir-counts/README.md)), makes the encoder leave out or inline the counting statements by experiment bits; `zsh scripts/lir-counts/rounds.sh peg <dir> 0 1 2 4 6 12` and `rounds.sh fm - 0 4 8 12` time each setting in four interleaved rounds. Bits: 1, no `dup` or `drop` at all; 2, no `drop` of a local known to hold 0; 4, `dup` and `drop` fast paths inline; 8, `unique`'s fast path inline. Every setting gave the same results as the unchanged module.

PEG, µs a statement, the median of four rounds (each 7 samples):

| Setting | run 1 (load 9.9 to 9.5) | ratio | run 2 (load 11.9 to 11.0) | ratio |
|---|---:|---:|---:|---:|
| 0, unchanged | 24.1 | 1 | 30.9 | 1 |
| 1, no counting at all (upper bound) | 12.4 | 0.52 | 16.3 | 0.53 |
| 2, no drop of a known null | (21.0, 22.9, 20.7 in an earlier run) | about 0.88 | 26.4 | 0.85 |
| **4, fast paths inline** | **16.6** | **0.69** | **21.0** | **0.68** |
| 6, fast paths inline, no drop of a known null | 15.5 | 0.64 | 20.8 | 0.67 |
| 12, fast paths and `unique`'s inline | (17.4 to 18.1 against 4's 17.0 to 19.4 in an interleaved run, load 19) | as 4 | 20.3 | 0.66 |

FM, ns a sample, the median of four rounds:

| Setting | run 1 (load 19.5 to 18.6) | ratio | run 2 (load 11.5 to 11.0) | ratio |
|---|---:|---:|---:|---:|
| 0, unchanged | 113.4 | 1 | 113.4 | 1 |
| 4, `dup`/`drop` inline (FM has none) | | | 112.3 | 0.99 |
| **8, `unique` inline** | **93.5** | **0.82** | **93.5** | **0.82** |
| 12, both | | | 92.6 | 0.82 |

Run 1 of each table used the same patch and timing script from the scratch directory before they were filed under `scripts/lir-counts/`; run 2 is the filed tools, unchanged. Reading them:

- **Inlining the fast paths takes a third off PEG** (0.68, 0.69) and **a fifth off FM** (0.82, 0.82). It is the largest single gain the profile names, and the cheapest to build.
- **What is left of counting after that is at most 22 to 25% of PEG's time** (16.3 against 21.0; 12.4 against 16.6). That bound includes the frees, which are real work; pass 2 can win only the counts it proves unneeded.
- **Leaving out the null drops pays before inlining (0.85 to 0.88) and is within noise after it** (6 against 4: 0.64 against 0.69 in run 1, 0.67 against 0.68 in run 2). Inlined, a null drop is a test of a local. It still belongs in pass 2, because it is the lowering emitting a drop it knows is of nothing (and 947 a statement is a third of the drops in the module's code size), but no time is promised for it.
- **`unique` inline adds nothing measurable to PEG** (244.5 calls a statement against 4,612 dups and drops).

After the fast paths are inline (setting 4; the profile command above with `EXP=4`, load 14, 18:41): `parseExpr#12` 15.2%, `map_find_8` 4.7%, `map_find_9` 2.9%, `rt_drop` 2.7%, `rt_release` 2.6% (now only the frees), `map_index_8` 2.3%, `rt_alloc_raw` 2.3%, `str_eq` 1.9%, `rt_grow` 1.3%, `truncate#31` 1.1%, `str_replace` 1.0%; the generated module is 50.6% of the samples. That is what pass 3's spike starts from.

### What the brief's figures got wrong

- **"The remaining bridge is ~10% of the run."** `cpuprof-groups.mjs` counted every Rust allocator sample as the bridge. With 2 bridged calls a statement left (802 at 400 statements, leaf `3C9XR8`), most of those samples were the compile's. Fixed in this leaf: a bridge-group sample whose nearest named caller is the compile now counts as the front end. On the 400- and 800-statement profiles of the unchanged port, the allocator group goes from 15.5% and 4.0% to 1.7% and 1.1%, and the whole bridge is 2.9% and 2.8%. The study's `3C9XR8` result carries a correction block.
- **"Reference counting ~15%."** The profile's `rt_drop` and `rt_release` were 15% of a run that included the compile (front end 24%), and `rt_dup` shows nowhere in it, though it runs 1,802 times a statement (likely inlined by V8 into its callers; not checked). Leaving the counting out halves the per-statement time (above).

## Order and why

1. **`inline-rc` first.** It is the largest measured gain on both workloads, it is local (one statement becomes a few, no analysis), it changes no ownership rule, and it changes what pass 2 is worth: before it the null drops alone were worth 12 to 15%, after it nothing measurable. Building pass 2 first would have chased a gain pass 1 takes anyway.
2. **Borrowing in `own.rs` second.** It is a change to the ownership rules, which every later pass and the C backend inherit, so it is worth doing once and carefully, and only for the shapes the counts show. Its bound (22 to 25%) is measured; its share of that is not, so its leaf reports counts first and time second.
3. **The spike third.** After two passes the profile is a different one; the next costs it names (map lookups, `parseExpr`'s body, FM's `sin`) each have more than one possible fix, and which one pays depends on numbers taken then.

**Where a pass lives.** Each is held to bench-eval by the pass runner (`pass::run_checked` and the parity harness after each pass, leaf `JkU0ws`) and reported, never gated, for speed and size. `inline-rc` is a LIR pass, not an encoder expansion like the experiment's: the LIR interpreter, the wasm encoder and a later C backend then run one program (the same reason `reuse-locals` runs in the lowering; bench-lir README, Decisions). Borrowing is a lowering change, not a LIR pass: the LIR no longer says which values alias or which owner outlives which use, and the lowering already decides every count (own.rs's rules); a LIR pass that paired `dup p` with a later `drop p` would have to prove no call between them can drop the other count, which the lowering knows and the LIR does not.

**Measured on V8 only.** The page also runs in WebKit, whose wasm tiers inline less than V8's; the fast paths inline in the LIR should help there at least as much, but no figure here says so.

## Passed over

Each with the profile figure that decides it, and what would un-park it.

- **Constant folding with `bench_lir::ops`.** No profile can name it, and V8's optimizing tier is expected to fold constants itself (not measured). Static count in PEG's LIR (`target/release/wb bench lir <dir>/peg-base.bench pegWork`): 43 conversions of a constant and 291 moves of a constant among 5,375 statements (lines of the printed LIR that are not declarations or braces). *Un-park when* the LIR interpreter, a C backend without an optimizer, a baseline wasm tier, or the compile's own time (the backlog's first-run cost) is the target; then it is a size and compile-time pass.
- **Copy propagation and dead locals.** Same reason: 623 local-to-local moves (12% of the statements, some of them dead, as `l32 = l6; l32 = l7` after `reuse-locals` shares slots), which V8's register allocator is expected to coalesce (not measured). `reuse-locals` already took the frame width (the reason locals mattered: depth). *Un-park* as constant folding.
- **Hoisting the hash of a loop-invariant string key.** PEG has no loop-invariant key: `str_hash` runs 465.5 times a statement because one `.ref` arm looks up the same `name` 4.8 times (`statOf`, the `st.stats[name] = ...` slot, the memo's find and slot with a `MemoKey` holding `name`, `ruleBody`), and `str_hash` itself is 0.6 to 0.7% of samples. The lookups as a whole (about 12% after pass 1) go to the spike, where fusing a read and a write of one key, or a cheaper record-key hash, are the options.
- **Reusing a list built per call** (`s.units.map(...)` in the literal test). `hof_map` runs 23 times a statement and its two lists are 46 of the 2,809 drops; it is under 0.5% of samples. *Un-park* if a workload builds such a list in a hot loop.
- **Inlining small functions.** `stepEnv#4` is 2.9% of FM's samples (4 calls a sample); PEG's helpers (`unitWidth`, `codeAt`, `isSilent`, `underCap`) are each under 0.5%. *Un-park* when the spike finds call overhead past a few percent.
- **FM's `sin`.** 34 to 36% of FM's samples are bench-math's `sin` in the core, reached through an import, where JavaScript calls V8's own `Math.sin`. That is a primitive, not a pass: the backlog's "primitives first" stage already names the math imports. Recorded for that stage.
- **The map index's rebuild rehashing its keys** (`map_index_8` 2.0 to 2.3%; 13 rebuilds over 800 statements, each hashing every `MemoKey` again although each slot keeps its hash). A runtime change, not a pass; to the spike.
- **The stage 2 legs' hooks.** Not profiled: compiled hooks need the resident sessions (`efz4L8`, open), so `wb-run` cannot run a leg's `step` compiled; on the LIR engine the legs run only as the scripted few-step parity checks of `tests/it/lir_packages.rs`, which are not workloads. The langplay leg's work is `runParse`, which the PEG workload times. Slice 2's measurement leaf (`measure` under `hgMskr`) times hooks per step once they compile; it is the place to rerun `lir-counts`'s questions for them.

## inline-rc: the leaf result

*2026-12-06, leaf `wN6DSr` (rc58).* The pass is `crates/bench-lir/src/inline_rc.rs`, first in `pass::default_pipeline()` (`[inline-rc, reuse-locals]`). The parity harness (`tests/lir_common`, `parity_passes`) now also asserts no block is live after each result is read, for the lowering and after every pass; a test-only `never-frees` variant (inline-rc with its `rt_drop` call at count 1 removed) passes every value and count check and is rejected naming itself (`a_wrong_inline_rc_that_never_frees_at_count_one_is_rejected_by_name`). bench-wasm's optics fixture moved with the pipeline and was re-blessed (`BLESS_GOLDEN=1 cargo test -p bench-wasm --test it optics_module`); `EMITTER_VERSION` is unchanged (the cache key hashes the IR, and nothing persists a cache).

Counts, PEG at 400 statements (`target/lir-counts/release/lir-counts /tmp/rc58/peg-base.bench pegWork @/tmp/rc58/args-400.json --per 400`, an unchanged tool; "before" is the same build with the pass left out of the pipeline), a statement:

| | before | after |
|---|---:|---:|
| `dup` in generated code / `rt_dup` called | 1,802.5 / 1,802.5 | 0 / 0 |
| `drop` in generated code / `rt_drop` called | 2,809.3 / 2,809.3 | 0 / 250.1 |
| `rt_release` | 3,056.3 | 497.0 |
| `unique` / `rt_unique_*` called | 244.5 | 0 |
| `rt_free` | 360.4 | 360.4 |

`rt_drop` runs 250 times and frees the blocks that walk their children (`rt_free` 360 in all, children included), so "about as often as blocks are freed" holds in the sense that each call frees one. FM `voice` (`--per 4410`): `rt_unique_1` and `_2` 21 calls to 0. Results equal before and after.

Speed, the interp-speed wasm runner built twice (the pass in and out of the pipeline), `RUNNER=<wasm> node scripts/lir-counts/time-exp.mjs <file> <fn> <small> <large> <units small> <units large> --samples 7` (time-variant.mjs plus a runner knob), PEG `peg-base.bench pegWork` 20 and 400 statements, FM `voice` 0.01 and 2 s at 44.1 kHz, four interleaved rounds, `uptime` 18:58, load averages 6.8 11.2 16.7 at the start and 6.6 11.1 16.6 at the end:

| | before (4 rounds) | median | after (4 rounds) | median | ratio |
|---|---|---:|---|---:|---:|
| PEG, µs a statement | 25.0, 25.1, 24.1, 24.9 | 24.95 | 15.3, 16.3, 17.5, 15.2 | 15.8 | 0.63 |
| FM, ns a sample | 103.0, 95.2, 102.3, 100.0 | 101.2 | 79.5, 82.6, 82.8, 80.5 | 81.5 | 0.81 |

The sizing run had 0.68 to 0.69 for PEG and 0.82 for FM; the pass lands at 0.63 and 0.81 (V8 only; WebKit not measured). Size, `target/peg-profile/release/peg-counters /tmp/rc58 base 400` (`pass::size`, then the encoded module): statements 5,224 to 8,218 (+57%), locals before `reuse-locals` 3,349 to 3,421, widest frame after it 67 to 70 locals, module 46,974 to 66,235 bytes bare (+19,261, +41%), 48,340 to 67,601 with the name section. The pass takes 97 microseconds, `reuse-locals` 494 (447 before).

Open questions, my calls: (1) **inline every site**: the call is the cost the pass removes, and a shared out-of-line path keeps it; the module grows 41%, which is a compile-time and first-run cost not measured here (if it matters, inline only `Dup` and `Unique` and leave `Drop` a call, or inline in hot functions; no figure says which). (2) **Keep `Dup`, `Drop` and `Unique` as the lowering's vocabulary** and expand them only here: a later pass that reasons about counts (the borrow leaf is a lowering change and does not need it) runs before this one. The prelude's own functions are not expanded.

## borrow: the leaf result

*2026-12-06, leaf `MbfPxK` (borrow58), on `105741f8`.* Two lowering rules, no LIR pass; bench-ir unchanged (every fact needed is in the IR function: which locals a `set`, a change or an `inout` argument names).

- **An `inout` write-back drops nothing.** `Fx::call` writes each `inout` result back with `write_back_place`, a store into a place that holds `place::Old::MovedOut` (the zeros `target_take` left; A051 keeps every other name off the place for the call), so no drop of the old value is emitted.
- **A value of owners that hold still stays borrowed** (`lower/borrow.rs`). A local is *unwritten* when no `set`, change, change `dst`, `Declare` or `inout` argument names it, and it is not an `inout` parameter: once bound it holds still for its scope. A borrowed value whose expression changes nothing and reads only unwritten locals (`Fx::stable`) is valid for as long as any local bound after it is in scope (scopes nest), so: a `let` of it to an unwritten local takes no count and is not bound for a drop (this is the IR's `let m = e` before `match e`, and `let k = name` before a map store); a `match` arm's payload, bound to an unwritten local, borrows a subject that is the switch's own temporary or a stable read; a `for` item bound to an unwritten local borrows the list the loop holds, and a `for` over a stable list holds no count of it. Parameters keep their meaning (borrowed, as decided); nothing changes what a parameter is.

Counts, PEG at 400 statements, a statement (`target/lir-counts/release/lir-counts <dir>/peg-base.bench pegWork @<dir>/args-400.json --per 400 --top 40 --lowering`, the tool's new flag that leaves inline-rc out so the lowering's own `dup` and `drop` statements are counted; "before" is `105741f8`; the instrumented run agrees with `LirEngine` on value and counts in both):

| | before | after |
|---|---:|---:|
| `dup` | 1,802.5 | 712.3 |
| `drop` | 2,809.3 | 772.2 |
| of which given null | 947.0 | 0.1 |
| `rt_release` | 3,056.3 | 1,019.2 |
| `rt_free` (blocks freed) / `rt_alloc` | 360.4 / 357.6 | 360.4 / 357.6 |
| `parseExpr`'s `dup`s | 1,192.4 | 382.5 |

The 0.1 null drops left are 23 a run, not a statement: `runParse`'s `st.stats[name] = ...` for each rule of the grammar, a store into a map entry the store itself adds (the old value is the zero the new entry starts with; whether a key is new is known only at run time). By shape (sites from the same runs' "hottest sites" and "by function"):

| Shape | before | after |
|---|---:|---:|
| (1) the `inout` write-back's drop of the zeroed slot (eight sites in `parseExpr`) | 947.0 drops | 0 |
| (2) `match e` on the parameter: `dup` of the subject / the `Expr` drops of `parseExpr` | 192.5 / 366.0 | 0 / 45.5 (the `ruleBody` results a call releases) |
| (3) a `for` item (`dup` of `load +12`) / the held `[Expr]` list's drops | 146.1 (75.5 at the hottest site) / 93.0 | 24.0 (all `truncate`'s slice, no `for`) / 0 |
| (4) the `.ref` arm's `dup` sites of 52 a statement / `statOf`'s `dup`s / `ruleBody`'s | five (260.0) / 195.0 / 136.5 | two (104.0: the string of the record `before.with(...)` makes, and the `name` the `MemoKey` record holds; the payload `name` and the map key's `let k = name` take none) / 97.5 / 91.0 |

Not done, and why (open question 2 of the leaf, "an owned local's last use moves it"): the `dup` of `before.rule` into the record `before.with(...)` stores (52, 39 and 6.5 a statement) and `before`'s drop at the scope's end, `return unwrap(t)` in `statOf` and `ruleBody` (97.5 and 45.5), and `hit = cached` (two `dup`s of 39 and of 25.5): about 250 `dup`s and as many drops a statement. Each needs the last use of an owned local, and moving out of a local that the scope's end still drops turns the drop into a drop of null, which this leaf's first criterion removes; doing it without one needs the drops at the scope's end, on every way out, to know which parts were moved (a liveness analysis of IR locals and their borrows). Recorded for the next leaf's spike, with these counts.

Size, `target/peg-profile/release/peg-counters <dir> base 400`: the lowering's statements 5,224 to 4,879, after inline-rc 8,218 to 6,520 (-21%), widest frame 70 to 61 locals, module 66,235 to 55,852 bytes bare (-16%).

Speed, the interp-speed wasm runner built from `105741f8` and from this tree (`cargo build --release --target wasm32-unknown-unknown --manifest-path scripts/interp-speed/wasm-runner/Cargo.toml --target-dir target/interp-speed-b58<before|after>`), `RUNNER=<wasm> node scripts/lir-counts/time-exp.mjs <dir>/peg-base.bench pegWork @<dir>/args-20.json @<dir>/args-400.json 20 400 --samples 7` and the same for `scripts/interp-speed/fm.bench voice '[220.0, 0.01, 44100.0]' '[220.0, 2.0, 44100.0]' 441 88200`, before and after interleaved in each round. Other agents were building throughout:

| Run (`uptime`) | PEG before, µs a statement | after | ratio of medians | FM before, ns a sample | after |
|---|---|---|---:|---|---|
| 19:17, load 21.6 to 21.5, 8 rounds | 29.8, 28.6, 24.2, 24.5, 24.6, 21.4, 19.3, 18.2 (median 24.35) | 23.9, 26.8, 23.2, 24.7, 21.2, 17.4, 17.3, 17.9 (22.2) | 0.91 | 123.6, 131.6, 109.0, 133.2, 132.1, 99.1, 91.2, 95.9 | 127.2, 130.7, 109.2, 139.6, 107.1, 95.4, 94.9, 95.0 |
| 19:22, load 22.0 to 20.9, the first 4 rounds (the last 4 ran into a load spike: PEG after 45 to 57) | 16.4, 17.3, 14.8, 17.9 (16.85) | 14.4, 15.8, 16.5, 15.7 (15.75) | 0.93 | 83.6, 85.4, 84.8, 86.1 | 82.6, 83.5, 83.0, 85.0 |

PEG takes 0.91 to 0.93 of its time a statement, against the 0.75 to 0.78 that leaving every count out would bound it at (section "Sizing the passes before building them"); FM is unchanged within the noise (it makes no `dup` or `drop`; its `stepEnv(&envs[k])` write-back holds no pointer). V8 only.

Tests: `crates/bench-lir/tests/it/borrow58.rs`, a count check on the lowering's own output per shape (red before, green after) and programs where the owner is changed or dropped while the borrowed value is live (an `inout` subject and a local subject reassigned in the arm while the payload is used, a list pushed to, replaced and truncated while its item is used, a parameter's owner released after the call, a field of a written record), held to bench-eval with no block live after each result, after the lowering and after every pass (`parity_passes`). bench-wasm's optics fixture moved with the lowering and was re-blessed; `EMITTER_VERSION` is unchanged (the cache key hashes the IR, nothing persists a cache, and the file is another leaf's).

## The leaves

Imported 2026-12-06 under `ft80ld` (session 58): `wN6DSr` (inline-rc), `MbfPxK` (borrow), `zLuoKO` (next). After that the tracker is the plan.

```yaml
tasks:
  - title: "bench-lir: inline-rc, the fast paths of dup, drop and unique in the LIR"
    ref: inline-rc
    desc: |
      Why: reference counting is about half of compiled PEG's time, and most of it is the calls into the runtime, not the counting: 87% of the 2,809 drops a statement never free anything, yet each is two calls (`rt_drop`, then `rt_release`) and a run block read. Inlining the fast paths measured 0.68 and 0.69 of PEG's time a statement (24.1 to 16.6 µs and 30.9 to 21.0 µs, two runs, load 10 and 11), and inlining `unique`'s took FM's `voice` to 0.82 of its time (113 to 93 ns a sample, two runs). Evidence and commands: project/2026-12-06-bench-lir-passes-plan.md, section "Sizing the passes before building them".

      What: a pass `inline-rc` in `pass::default_pipeline()`, before `reuse-locals` (it makes temporaries, which reuse-locals then shares), that rewrites each `Dup(p)` into: if p is not 0, load its count; if the count is not 0 (0 is an immortal constant), store count + 1. Each `Drop { value: p, heap: h }` into: if p is not 0, load its count; above 1, store count - 1; exactly 1, call `rt_drop(p, h)` (which frees and walks the children); 0, nothing. Each `Unique { dst, value: p, heap: h }` into: a count of 1 gives p itself, anything else calls `rt_unique_<h>(p)`. These are the runtime's own tests (prelude.rs: `count_or_return`, `release`, `unique`), so the behavior is the runtime's: the same frees, the same live-block count, the same copy count.

      Already decided: passes live in bench-lir's pipeline, not in a backend's encoder, so the LIR interpreter, the wasm encoder and a later C backend run one program (crates/bench-lir/README.md, Decisions: reuse-locals); each pass is held to bench-eval by `pass::run_checked` and the parity harness after each pass, and a gate is trusted only once it has caught a wrong pass (tests/pass_runner.rs holds three); speed and size are reported, never gated (Manuel's rule, project/backlog.md). The experiment that sized this (scripts/lir-counts/rc-experiment.patch, bits 4 and 8) did it in the encoder; that patch is a measurement, not a design to copy.

      Seams: crates/bench-lir/src/pass.rs (the pipeline), a new src/inline_rc.rs, src/prelude.rs (the runtime it calls; its functions stay, since `rt_drop` is still called at count 1 and by the child walks), `Program::runtime` for the function ids, tests/pass_runner.rs and tests/lir_common (the gate), crates/bench-wasm (no change expected: it encodes the LIR it is given; a module's size grows, report it). bench-wasm's goldens may move with the pipeline; bump the emitter version if the module cache key needs it (bench-wasm README).

      Out of scope: removing any count (leaf borrow); changing the runtime's functions; the encoder.

      Open (the builder's call): whether a function with many sites should call a shared out-of-line fast path instead of inlining every site (only if the size grows enough to matter; report the size before and after with scripts/peg-profile/counters, which prints the module's bytes); whether to keep the statements `Dup`/`Drop`/`Unique` in the LIR as the lowering's vocabulary and expand them only in this pass (recommended: yes, so a later pass still sees them before expansion; run inline-rc after any pass that reasons about counts).

      Risks: a fast path that differs from the runtime by one case (count 0, null, or 1) shows only as a leak or a double free, not as a wrong value; the gate must check live blocks after each pass, not only values. The measured gains are V8's; WebKit is not measured.

      Tier: Sonnet.
    criteria:
      - "inline-rc is in pass::default_pipeline before reuse-locals, and the pass runner's corpus sweep, the ports and the 200 fast progen seeds pass the parity harness after it, with no block live after each result is read (cargo test -p bench-lir)"
      - "A deliberately wrong inline-rc (one that never frees at count 1) is rejected by the parity suite, naming the pass, in tests/pass_runner.rs"
      - "scripts/lir-counts on PEG at 400 statements shows rt_drop called about as often as blocks are freed (about 360 a statement, from 2,809) and rt_dup not at all; on FM, rt_unique not at all"
      - "Speed and size before and after are recorded with their commands and uptime in the plan doc's leaf result: PEG and FM with scripts/peg-profile/time-variant.mjs (or time.mjs), and the module's bytes"

  - title: "bench-lir: borrow where the owner outlives the use, and drop nothing an inout call moved out"
    ref: borrow
    blockedBy: [inline-rc]
    desc: |
      Why: after inline-rc, counting is still at most 22 to 25% of compiled PEG's time (inline-rc's setting against leaving every dup and drop out, two runs; project/2026-12-06-bench-lir-passes-plan.md, "Sizing the passes before building them"). The counts name where the needless counts come from (same doc, "What the generated code does, counted"; per statement at 400): 947 of the 2,809 drops are of null, all from the inout write-back; 1,802 dups take a count of a value whose owner is still alive for as long as the copy is used.

      What: the lowering stops emitting those counts, by its ownership rules in crates/bench-lir/src/lower/own.rs, not by a LIR pass (the LIR no longer knows which owner outlives which use). The shapes, each with its count: (1) the inout write-back: an inout argument is moved out of its place and the slot zeroed before the call; after the call the write-back drops the slot's old value, which is that zero (eight sites in parseExpr, 947 a statement); (2) a `match` on a parameter dups the parameter for the match's subject (192.5 a statement, dropped on every way out), though a parameter is borrowed for the whole call; (3) a `for` item is dup'd though the loop holds the list (75.5 a statement at the hottest site); (4) in the `.ref` arm, the payload `name` bound from the borrowed subject is dup'd, and an owned temporary record is stored into a map with a dup and then dropped at its scope's end, where its last use could move it (five sites of 52; `statOf`'s parameter: two of 97.5). Start by reproducing these counts (scripts/lir-counts, its README) and reading the LIR (`wb bench lir <file> parseExpr`), then remove the shapes the rules can prove, in order of count.

      Already decided: parameters are borrowed, a local owns its pointers, an owned value that is only looked at is released (own.rs's rules; design section 2 of project/2026-12-05-bench-wasm-design.md); copy-on-write's `Unique` before a change stays (a borrowed value may be shared); every change is held to bench-eval by the parity harness and the pass runner's sweep; speed is reported, never gated.

      Seams: lower/own.rs (`own`, `release`, `bind`), lower/stmt.rs (`switch`, the `for` loop in stmt_loops.rs), lower/place.rs (moving an inout argument out) and the call's write-back in lower/expr.rs; bench-ir is not changed unless a borrow needs a fact only the IR has (then say so in the report).

      Out of scope: Perceus-style reuse of a freed block for the next allocation of the same size (no profile names allocation: rt_alloc_raw is 2.1 to 2.3%); a general borrow inference across functions.

      Open (the builder's call, measured): which of shapes 2 to 4 the rules can prove without new analysis; whether a `let` bound to a borrowed value can stay borrowed when nothing in its scope writes the owner (the general form of 2 and 3), and whether an owned local's last use can move it instead of dup and drop (the general form of 4's temporary, Perceus's dup/drop fusion). The user's call: none expected; a change to what a parameter means (for example, owned parameters) is a design question and goes back to the integrator.

      Risks: a borrow that outlives its owner is a use after free that the parity tests catch only when a free actually happens in between; add a test per shape where the owner is changed or dropped while the borrow is live (an inout write to the matched value, a push to the list being iterated). The gain is bounded but not measured: it may be well under the bound.

      Tier: Opus (a change to the ownership rules every backend inherits).
    criteria:
      - "scripts/lir-counts on PEG at 400 statements shows no drop given null, and fewer dups a statement than 1,802, each removed shape named with its count before and after, in the plan doc's leaf result"
      - "For each removed shape, a test where the owner changes or is dropped while the borrowed value is live agrees with bench-eval and leaves no block live (cargo test -p bench-lir)"
      - "The parity harness, the pass runner's corpus sweep, the ports and the 200 fast progen seeds pass"
      - "PEG's and FM's time before and after is recorded with its command and uptime"

  - title: "Re-profile compiled Bench after the first passes and detail the next"
    ref: next
    blockedBy: [borrow]
    labels: [planning]
    desc: |
      Why: after inline-rc and borrowing, the profile is a different one, and the next costs it names each have more than one fix. Measured now, after inline-rc's fast paths only (project/2026-12-06-bench-lir-passes-plan.md, "Sizing the passes before building them", last paragraph): PEG's map lookups (`map_find_8` on the memo's `MemoKey` keys 4.7%, `map_find_9` on the rule stats' string keys 2.9%, `map_index_8` 2.3%, `str_eq` 1.9%: about a quarter of the generated module), `parseExpr`'s own body 15.2% (every recursive call passes the flattened `inout State` as 14 parameters and 10 results, moved out and back in), FM's `sin` (34 to 36%, a primitive in the core through an import).

      What: one profile and one count of each workload after the two passes (scripts/peg-profile's cpuprof-groups.mjs on a run at 800 statements; scripts/lir-counts), and a short dated plan or findings doc that proposes the next leaves, each tied to a figure with its command, ending in a tasks block for the integrator to import. Questions to answer: (a) do repeated lookups of one key (one `.ref` arm looks up `name` 4.8 times; `st.stats[name] = f(st.stats[name])` is a find then a slot) pay to fuse, or is the record-key hash the cost; (b) does the map index's rebuild, which hashes every key again although each slot keeps its hash, show past a few percent; (c) what in `parseExpr`'s body costs: the inout moves, the checked arithmetic, the step charges (scripts/interp-speed's `--strip` measures the last two), or the match; (d) for FM, what is left besides `sin`, which goes to the primitives stage (project/backlog.md, "optimizing compiled Bench"). Also profile a stage 2 leg's hooks if compiled hooks have landed by then (`efz4L8`).

      Out of scope: building any pass.

      Tier: Opus (discovery).
    criteria:
      - "A dated doc in project/ records each workload's profile and counts after the two passes, with commands and uptime, and answers questions (a) to (d)"
      - "It proposes the next leaves, each tied to a figure, in a tasks block, and names what it passed over and why"
```
