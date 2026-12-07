# Findings: compiled Bench re-profiled after inline-rc and borrowing

*2026-12-06, session 59, leaf `zLuoKO` (prof59), under `ft80ld` ("Optimizing compiled Bench: primitives first, then passes"). A spike: it builds no pass. On `d73b02ac` (inline-rc `105741f8` and the borrow rules `0b30393d` landed). Inputs: [the passes plan](2026-12-06-bench-lir-passes-plan.md) (its figures before and after each pass), the backlog entry "optimizing compiled Bench".*

## The short version

**Compiled PEG now runs at JavaScript's speed, and FM at 1.35 to 1.8 times it.** PEG: 0.77x to 1.09x warm JavaScript a statement in four runs (1.85x before the two passes); FM's `voice`: 1.35x to 1.78x a sample (2.42x before). Slice 1's bar is 3x, so no workload misses its bar; the next leaves are small, and after them the stage can park until one does (or until `hmeV71` times the hooks per step).

The answers, each with its figure below:

- **(a) Fusing repeated lookups of one key pays little, and the record-key hash is not the cost.** The `name` lookups into the rule stats are about 3.6% of PEG's samples in all; fusing them saves at most half. A memo lookup costs four to five times a stats lookup with the same string hash, so what a memo lookup pays for is probing a large table, half of it twice: `map_slot` finds a key the program has just found missing, then hashes it again to insert it. And the form a program would write to fuse a read and a write, `m[k, default: v].f += 1`, costs **three** lookups where `statOf` and a store cost two.
- **(b) The memo index's rebuild is 2.6 to 3.4% of samples** (13 rebuilds over 800 statements, about 82 rehashed keys a statement), at the edge of "a few percent". Worth fixing only together with `map_slot`'s double hash, in one small runtime leaf.
- **(c) `parseExpr`'s body (12 to 16% of samples): no single cost dominates.** Checked arithmetic: nothing measurable. Step charges: 0 to 8% of PEG's time, within the noise of five runs. The flattened `inout` state: 2 to 3 ns more a call than a narrow one, 3 to 5% of PEG. The `match`: a chain of at most nine tag tests, not measured.
- **(d) FM's `sin` is about 1.25x V8's `Math.sin`, and everything else is about 2x JavaScript's.** With `sin` replaced in both (`fm-N`), compiled is 34 to 52 ns a sample against JavaScript's 14 to 21. Doing three candidate passes by hand takes at most 7% off; the samples list's `push` 4 to 11%; checks and charges at most 5%. Most of the generated code's gap is not attributed yet: a spike leaf below.

  > **Attributed (2026-12-06, leaf `YndkFZ`):** the gap is the inline uniqueness tests' copy paths. V8 inlines them into the loop and then spills the loop's values to the stack. Without them compiled FM is at JavaScript's time (`fm-N` 15.8 against 16.8 ns, `fm` 54.8 against 54.5). In steady state the push reads 0 to 6%, not 4 to 11%. See [the FM findings](2026-12-06-fm-generated-code-costs.md).

**A method finding that changes earlier figures' reading:** compiled timings in node move 15 to 30% with V8's wasm tiering, and `time.mjs --strip` measures its unstripped row first, while the runner is still tiering up. One FM `--strip` run read checks and charges as 20% of the time; two reruns and a run with each setting in its own process read 0 to 5% (section "Method"). `node --no-liftoff` makes the spread a few percent.

Next leaves (the `tasks:` block): steady-state timing in the tools; a `default:` place change as one lookup; `map_slot` hashing once and the index growing from its stored hashes; a spike sizing FM's index checks, uniqueness tests and stores. Passed over, each with its figure: section "Passed over".

## Setup

On this worktree, 18 cores, three other agents building Rust throughout. **Every wall time below is load-sensitive** and carries the `uptime` load average (1 minute) of its run; counts are not. Compare ratios within one run only.

```sh
cargo build --release --target wasm32-unknown-unknown --manifest-path scripts/interp-speed/wasm-runner/Cargo.toml --target-dir target/interp-speed
cargo build --release --manifest-path scripts/lir-counts/Cargo.toml --target-dir target/lir-counts
cargo build --release --manifest-path scripts/peg-profile/counters/Cargo.toml --target-dir target/peg-profile
cargo build --release -p wb-cli
node scripts/peg-profile/variants.mjs <peg>          # peg-<v>.bench, args-<n>.json
node scripts/peg-profile/fm-variants.mjs <fm>        # fm-<v>.bench, fm-N.js
```

(The runner's `Cargo.lock` picked up `wb-commands`' three new dependencies on this build.)

## PEG

**Speed** (`node scripts/interp-speed/time.mjs --only peg --skip-interp --strip --samples <n>`, per statement, 20 and 400 statements):

| Run (load) | JS warm | compiled | ratio | no checks | no charges | neither |
|---|---:|---:|---:|---:|---:|---:|
| 20:13 (6.0), 7 samples | 12.27 µs | 13.33 µs | 1.09x | 13.39 | 12.17 | 11.74 |
| 20:13 (5.6), 7 samples | 15.11 µs | 13.97 µs | 0.92x | 14.06 | 12.99 | 13.00 |
| 20:20 (10.1), 9 samples, `node --no-liftoff` | 16.73 µs (spread 37%) | 12.90 µs | 0.77x | 12.53 | 12.52 | 11.89 |

Results equal JS's in every row (9,801 nodes, 76,988 steps, 2,600 memo hits).

**Profile** (`node --cpu-prof --cpu-prof-interval 50 --cpu-prof-dir <prof> scripts/lir-counts/time-exp.mjs <peg>/peg-base.bench pegWork @<peg>/args-800.json @<peg>/args-800.json 800 800 --samples <n>`, then `node scripts/peg-profile/cpuprof-groups.mjs <prof>/*.cpuprofile 60`), two runs:

| | 20:12 (10.0), 5 samples | 20:20 (8.7), 15 samples |
|---|---:|---:|
| generated module | 48.4% | 60.3% |
| front end, lowering, encoding (each `bench run` checks and lowers again) | 29.1% | 25.5% |
| bridge (all four groups) | 3.6% | 3.7% |
| `parseExpr#12` | 12.1% | 15.9% |
| `map_find_8` (the memo, `MemoKey` keys) | 6.4% | 7.6% |
| `map_index_8` (the memo's index rebuilt) | 2.6% | 3.4% |
| `map_find_9` (the rule stats, string keys) | 2.4% | 3.6% |
| `str_eq` | 2.2% | 2.7% |
| `rt_drop` / `rt_release` (frees only, since inline-rc) | 2.9 / 2.4% | 3.1 / 3.0% |
| `rt_alloc_raw` | 2.2% | 3.3% |
| `map_slot_8` / `map_find_1` / `rt_index_put` / `map_slot_9` | 1.0 / 0.7 / 0.4 / 0.2% | 0.9 / 0.7 / 0.5 / 0.4% |
| strings for failure text (`str_replace`, `str_cat`, `escapeShow`, `str_count`, `str_match_at`) | 3.6% | 4.5% |

In the second run the map functions are 20.8% of samples, a third of the generated module's; counting (`rt_drop`, `rt_release`, `rt_alloc_raw`, `rt_grow`, `rt_free_raw`, `rt_kids_3`) is 12.5%, a fifth of it. `str_hash` does not reach the top 60 (under 0.3%).

**Counts** (`target/lir-counts/release/lir-counts <peg>/peg-base.bench pegWork @<peg>/args-400.json --per 400 --top 60`; the instrumented run agrees with `LirEngine` on value and counts), a statement:

| | |
|---|---:|
| `rt_drop` (frees, behind inline-rc's fast path) / `rt_release` | 250.1 / 497.0 |
| `rt_alloc` / `rt_free` / `rt_grow` | 357.6 / 360.4 / 53.6 |
| the lowering's own `dup` / `drop` / `unique` (`--lowering`) | 712.3 / 772.2 / 244.5 |
| `parseExpr` calls | 192.5 |
| `str_hash` / `str_eq` | 465.5 / 276.4 |
| `map_find_9` / `map_slot_9` (stats; `map_slot` calls `map_find` first) | 195.1 / 97.6 |
| `map_find_8` / `map_slot_8` (memo) | 97.5 / 45.5 |
| `rt_index_put` (45.5 inserts, the rest rebuilds) | 127.5 |
| `map_find_1` (`ruleBody`'s rule lookup) / `map_find_7`, `map_slot_7` (expected set) | 45.5 / 23.5, 23.5 |
| `map_index_8` over the whole run at 800 statements (`--per 1`) | 13 |

The `.ref` arm runs 52 times a statement. Its stats lookups: `statOf` finds (97.5) and the store's `map_slot` (97.6, each a find first). Its memo lookups: `st.memo[key]` finds (52), and on a miss (45.5) `map_slot_8` finds again, misses again, and hashes the key a third time to insert it. The stats keys and the rule names the grammar's `.ref` nodes hold are different blocks, so every stats and rules hit compares bytes (most of `str_eq`'s 276 calls); the memo's keys hold the very `name` block, so its compares take `str_eq`'s identity test first (read from the LIR and the port, not counted apart).

Size (`target/peg-profile/release/peg-counters <peg> base 400`): the lowering's 4,879 statements, 6,520 after inline-rc; widest frame 61 locals (`parseExpr`); module 55,852 bytes bare; 2 bridged calls a statement (`String.chars`, `chars`).

## FM

**Speed** (`time.mjs --only fm --skip-interp --strip`, per sample, 0.01 s and 2 s at 44.1 kHz):

| Run (load) | JS warm | compiled | ratio | no checks | no charges | neither |
|---|---:|---:|---:|---:|---:|---:|
| 20:13 (5.4), 7 samples | 49.5 ns | 88.2 ns | 1.78x | 74.8 | 70.4 | 70.1 |
| 20:21 (8.2), 9 samples | 58.2 ns | 89.8 ns | 1.54x | 90.8 | 93.7 | 89.8 |
| 20:20 (9.5), 9 samples, `--no-liftoff` | 57.0 ns | 77.0 ns | 1.35x | 77.7 | 76.5 | 75.1 |
| 20:21 (7.9), 9 samples, `--no-liftoff` | 58.4 ns | 93.4 ns | 1.60x | 93.7 | 86.7 | 88.1 |

Results equal JS's to 13 digits.

**Profile** (the PEG command on `scripts/interp-speed/fm.bench voice '[220.0, 0.01, 44100.0]' '[220.0, 20.0, 44100.0]' 441 882000 --samples 5`, 20:13, load 5.4): generated module 51.8% (`voice#0` 50.9%, `stepEnv#4` 0.8%: V8 inlines it now), **bench-math 32.5%** (`sin` 17.9%, `rem_pio2` 11.9%, the import's wrapper 2.7%), front end 8.7%. `cpuprof-groups.mjs` counted bench-math as "other" until this leaf; it is a group of its own now.

**Counts** (`lir-counts scripts/interp-speed/fm.bench voice '[220.0, 0.1, 44100.0]' --per 4410`): 4 `stepEnv` calls a sample; no `dup`, `drop`, `alloc`, `unique` or free in the runtime (inline-rc took the 21 `unique` calls); `sin` is an import, which the tool does not count (4 a sample, from the source).

**Without `sin`** (`fm-N.bench` and its twin `fm-N.js`: the phase times 0.1 stands in for its sine; equal results, sum 13,226.341368893101 at 2 s). JS: `node scripts/peg-profile/fm-js.mjs <fm>/fm-N.js` (fm.js and its twin, the median of 9 warm calls at 2 s, four rounds; the first two runs used the same code from the scratch directory before it was filed); compiled: `zsh scripts/peg-profile/interleave.sh --no-liftoff 3 voice '[220.0, 0.01, 44100.0]' '[220.0, 20.0, 44100.0]' 441 882000 scripts/interp-speed/fm.bench <fm>/fm-N.bench`:

| (load 16 to 17, 20:25 to 20:26) | with `sin` | without | so `sin`, a sample (4 calls) |
|---|---:|---:|---:|
| JS, two runs of four rounds | 57.6 to 61.2; 48.1 to 60.7 ns | 20.2 to 21.0 (one round 42.4); 14.3 to 15.5 ns | about 34 to 40 ns |
| JS, a third run (20:30, load 9.1) | 52.7 to 68.9 ns | 16.4 to 22.1 ns | about 36 ns |
| compiled, three rounds | 75.8 to 91.2 ns | 33.7 to 39.1 ns | about 42 to 52 ns |

So `sin` costs about 1.25x what V8's native `Math.sin` does (both are fdlibm; bench-math's runs as wasm), and the rest of the sample about 2x. A loop of `Math.sin` alone took 6.9 to 11.3 ns a call (an inline `node -e` loop, 20:17, load 12.5), against about 8 ns a call compiled from the profile's share.

**What the rest is** (`fm-variants.mjs`; `zsh scripts/peg-profile/interleave.sh 5 voice '[220.0, 0.01, 44100.0]' '[220.0, 20.0, 44100.0]' 441 882000 <fm>/fm-{base,P,R,E,PRE}.bench`, 20:15 to 20:16, load 4.7 to 4.9, medians of five rounds): base 76.4 ns; `P` (one field read from a list item instead of the whole six-field `Op`) 76.7; `R` (each list item read and written once in the turn update) 76.2; `E` (`stepEnv(&envs[k])` through a local, so no zeroing of the item's six slots and one index check) 75.0; `PRE` (all three) 71.2, **0.93** of base. Each alone is within the noise; V8 removes most of it already. `NL` (the samples counted instead of pushed) against `N`: 46.0 against 50.4, 45.8 against 47.8, 46.6 against 52.4 (`--no-liftoff`, 20:26, load 16): 4 to 11%. The LIR of the operator loop's body (`target/release/wb bench lir scripts/interp-speed/fm.bench voice`) shows what else runs each operator step: 13 index checks (12 on any one path), 6 uniqueness tests (`envs` and `turns` twice each), every `int` operation widened to `i64` and range-checked (`k + 1`, `k - 1`, and `k >= 0` widened too), and a tick; none of these is priced by itself yet.

## The answers

**(a) Repeated lookups of one key.** Price per call, from the second profile's shares and the counts: a stats find (a hit in a 23-entry indexed map, string bytes compared) is 3.6% / 195.1 = 0.018% of samples a call a statement; a memo find (a miss, mostly, in a map of up to 36,400 entries at 800 statements) is 7.6% / 97.5 = 0.078%, four to five times more, with the same `str_hash` and one more word mixed. So the hash is not what a memo lookup pays for; the probe of a large, mostly missing table is. Fusing the stats' find and store saves at most half of 3.6% (and `statOf` is a separate function, so only inlining would let a pass see both). Fusing the memo's find and its store is not sound across the recursive parse between them (it inserts and may rebuild the index); what can go is the second probe and the third hash *inside* `map_slot` (45.5 a statement each), bounded by half of `map_find_8`'s 7.6% plus `map_slot_8`'s 0.9%.

Variant `F` (`variants.mjs F`) writes the three stat updates as `st.stats[name, default: <statOf's fallback>].<field> += 1`, the one-place form LANGUAGE.md's `[map.default]` teaches. It **adds** 97.5 finds a statement (`map_find_9` 195.1 to 292.6; `lir-counts <peg>/peg-F.bench`): the IR lowers a `default:` place as a `KeyMissing` find, a conditional store, a read (a find) and the store (`map_slot`, a find), three lookups where one `map_slot` and its `added` flag would do (bench-ir `lower/place.rs`, `flush_inserts`, `split_own_entry`). Its time is base's within the noise (ratios 0.90 to 1.14 in eight of nine interleaved rounds, 1.57 in one; `interleave.sh` at 20 to 800 statements, 20:16 and 20:19, load 4.9 to 9.2), because it also drops `statOf`'s call and the `with` copy.

**(b) The index rebuild.** `map_index_8` is 2.6% and 3.4% of samples in the two profiles (5.4 to 5.6% of the generated module); it runs 13 times at 800 statements and rehashes about 82 keys a statement (`rt_index_put` 127.5 less 45.5 inserts). Each slot already holds its key's hash, so a rebuild from the old index would keep the puts and drop the hashes; a bound of 3.4%, likely half of it. Not worth a leaf alone; with (a)'s `map_slot` hash-once it makes one runtime leaf (below).

**(c) `parseExpr`'s body** (12.1% and 15.9% of samples). By part:

- *Checked arithmetic*: 0 within noise (the `no checks` rows above, and `STRIP=1` in its own process: 18.7 against 18.6 and 16.9 against 17.1 µs, 20:21, load 7.5 to 8.0; later rounds of that run hit a load spike to 13.8 and are not read).
- *Step charges*: 0 to 8% (`no charges` 0.91, 0.93 and 0.97 of compiled in the three `time.mjs` runs; `STRIP=2`: 17.3 against 18.6 and 17.9 against 17.1). Within the noise of the method (section "Method").
- *The `inout` state*: `micro.bench`'s `wideCalls` (parseExpr's shape: a seven-field record of which three counted and a list `inout`, a context record, a box, `fails`) against `narrowCalls` (a two-field record): 5.2 against 2.1 ns a call (20:14, load about 5), then 4.5 to 5.3 against 2.1 to 3.2 (`--no-liftoff`, three rounds, 20:20, load 10 to 13). At 192.5 calls a statement, 2 to 3 ns more a call is 0.4 to 0.6 µs, 3 to 5% of a 13 µs statement. Moving the `.ref` arm into its own function (variant `D`) changes nothing measurable (0.84 to 1.40 of base over nine rounds, the same runs as `F`): the frame's width no longer matters.
- *The `match`*: a chain of `if`s on the tag, at most nine tests a call (the LIR: `i32.eq l0, <n>` 18 times in `parseExpr`); not timed.
- The rest is the arms' own work: the literal arm's `units.map` and native slice and compare, the `.ref` arm's lookups above and its records.

**(d) FM besides `sin`.** About 2x JavaScript's time for the same arithmetic (34 to 52 ns against 14 to 21 a sample); of that, three hand-applied passes take 7%, the `push` 4 to 11%, checks and charges up to 5%. The remainder is not attributed by any measurement here; the candidates the LIR shows are index checks, uniqueness tests and the `i64` widening of `int` operations, which only an experiment build (as `rc-experiment.patch` sized reference counting) can price. `sin` itself is 1.25x V8's, which is the price of bench-math being the same everywhere (V8's `Math.sin` is native code and not guaranteed to agree across engines).

**The stage 2 legs' hooks** are not profiled: the sessions landed (`efz4L8`), but wb-run's compiled hooks are leaf `4t2h3R`, open (lir59 is lowering `rng.next()`), and the measurement leaf `hmeV71` waits on it. The langplay leg's work is `runParse`, which the PEG workload times.

## Method

- **V8's wasm tiering moves compiled timings.** With node's defaults, one process's 20 large samples of PEG at 400 statements ranged 12.6 to 45.8 ms (20:18, load 10); with `node --no-liftoff`, 8.6 to 10.9 ms after a first call of 2.5 s that compiles the whole runner optimized. Short large sizes suffer most: base PEG at 20 to 100 and 20 to 200 statements read 33 to 42 µs a statement by default and 9.7 to 14.4 with `--no-liftoff`, where 400 and 800 read 15.6 to 17.7 and 11.6 to 13.1 (`node [--no-liftoff] scripts/lir-counts/time-exp.mjs <peg>/peg-base.bench pegWork @<peg>/args-20.json @<peg>/args-<n>.json 20 <n> --samples 7` for n = 100, 200, 400, 800 in turn, four rounds each, 20:17 to 20:18, load 10 to 12; the per-sample times are from a scratch copy of `time-exp.mjs` that prints each sample). The generated module is instantiated once per process and cached (counted by wrapping `coreImports`' `instantiate`: 1 over 5 runs), so it is not recompiled per call; what tiers is the runner's own code. A `--cpu-prof` run cannot use `--no-liftoff` (the 2.5 s compile is then most of the profile).
- **`time.mjs --strip` times the unstripped row first.** Its first FM run read 88.2 ns, then 74.8, 70.4, 70.1 with checks, charges or both left out (20%); the next default run read 89.8, 90.8, 93.7, 89.8 and the `--no-liftoff` runs 77.0, 77.7, 76.5, 75.1. `scripts/lir-counts/time-exp.mjs` takes `STRIP=<bits>` now, so each setting runs in a process of its own and the settings interleave. Recorded as a trap in `scripts/interp-speed/README.md`; it may have inflated the slice 1 figure "checks and step charges cost 4% or less" in either direction, which is not rechecked here.

## Passed over

Each with the figure that decides it, and what would un-park it.

- **A cheaper record-key hash.** `str_hash` is under 0.3% of samples at 465.5 calls a statement, and a memo find costs 4 to 5 times a stats find with the same hash (answer (a)). *Un-park* if a profile shows long string keys, as bench-lir's README already says.
- **Fusing `statOf`'s find with the store that follows** across the call (inlining first): at most half of `map_find_9`'s 3.6%. *Un-park* with an inlining pass, if one is ever built.
- **Interning strings, so equal names are one block and `str_eq` takes its identity path**: `str_eq` is 2.2 to 2.7% of samples (276 calls a statement, most of them byte compares of stats and rule names). A codec or lowering change with its own costs (an intern table per run). *Un-park* if a workload's `str_eq` share passes 5%.
- **Step charges in a register, or one charge per straight-line block**: 0 to 8% of PEG, 0 to 5% of FM, within the noise. *Un-park* when a steady-state run (`--no-liftoff`, `STRIP=2` in its own process) shows over 10%.
- **Passing a wide `inout` record by address instead of flattened** (14 parameters in, 10 results out in `parseExpr`): 3 to 5% of PEG by the micro-benchmark, and a calling-convention change every backend inherits. *Un-park* for a workload with a wider state or deeper recursion where the micro-benchmark's 2 to 3 ns a call adds to more than 10%.
- **Dispatching a `match` by `br_table`**: at most nine tests a call, not measured; V8 may already turn the chain into a jump. *Un-park* for a union of dozens of cases.
- **The failure text built and dropped** (`noteFail`'s strings, 4.1 to 4.5% of samples): the program's choice, which the port's variant `C` already showed; no pass can know a string is unused once `noteFail` is a call.
- **Calling V8's `Math.sin` instead of bench-math's**: about 0.25x of 34 to 40 ns a sample to win, but it would break the same-answer-everywhere guarantee bench-math exists for.
- **The compile per `bench run` call** (25 to 29% of these profiles): a session compiles once; the first run's latency is the backlog's separate item, and `hmeV71` measures compile time.
- **The stage 2 legs' hooks**: waiting on `4t2h3R` (above).

## The leaves

For the integrator to import under `ft80ld` (not imported by this leaf). Priority in this order; the stage may park after them, since no workload misses its bar.

```yaml
tasks:
  - title: "interp-speed and peg-profile: steady-state compiled timings, and --strip without an order bias"
    ref: steady
    desc: |
      Why: every later pass is sized by these tools, and their compiled figures move 15 to 30% with V8's wasm tiering. With node's defaults, one process's 20 large samples of PEG ranged 12.6 to 45.8 ms; with `node --no-liftoff`, 8.6 to 10.9 ms after one 2.5 s optimizing compile of the runner. And `time.mjs --strip` times its unstripped row first, while the runner still tiers up: one FM run read checks and charges as 20% of the time, two reruns and per-process runs as 0 to 5%. Evidence and commands: project/2026-12-06-compiled-bench-reprofile.md, section "Method".

      What: `scripts/interp-speed/time.mjs` and `scripts/peg-profile/time-variant.mjs` (and `scripts/lir-counts/time-exp.mjs`) time compiled rows in V8's steady state by default (for example `v8.setFlagsFromString('--no-liftoff')` before the runner is compiled, or a warm-up long enough to tier up; the builder's call, measured), say which in their output, and keep a flag for the old behavior; `--strip` interleaves its four settings over rounds instead of timing them in a fixed order. The READMEs' Traps (added by leaf zLuoKO) are updated or deleted.

      Already decided: speed is reported, never gated (project/backlog.md, Manuel's rule); compare ratios within one run and print `uptime` (interp-speed README).

      Seams: scripts/interp-speed/time.mjs, scripts/peg-profile/time-variant.mjs, interleave.sh, scripts/lir-counts/time-exp.mjs and rounds.sh, their READMEs. No product code.

      Out of scope: profiles (`--cpu-prof` cannot use `--no-liftoff`: the compile would be most of the profile).

      Tier: Sonnet.
    criteria:
      - "time.mjs --only peg --skip-interp and --only fm print a compiled spread of 5% or less at a load average under 10, with uptime recorded in the leaf's note"
      - "time.mjs --strip runs its settings interleaved, and a recorded run shows each setting's rounds"
      - "The READMEs say which mode the tools time in and how to get the other"

  - title: "bench-ir and bench-lir: a map entry's default: place change looks the key up once"
    ref: default-place
    desc: |
      Why: `m[k, default: v].f += 1` is the form LANGUAGE.md's [map.default] teaches for changing a map entry in place (counting, grouping, a stat per key), and compiled it costs three lookups where one would do: a `KeyMissing` find, the store of the default when missing, a find to read the entry, and the store (`map_slot`, which finds first). Measured on the PEG port with its three stat updates written in that form (scripts/peg-profile/variants.mjs, variant F): `map_find_9` goes from 195.1 to 292.6 calls a statement at 400 statements (scripts/lir-counts), one more lookup per update than the read-then-store it replaces. Evidence: project/2026-12-06-compiled-bench-reprofile.md, answer (a). Serves the PEG playground's stats (langplay) and any workbench that counts by key.

      What: a change through a `default:` place makes one `map_slot` (its `added` flag says whether to store the default) and then reads and writes the entry by its position, when nothing between the lookup and the store can change the map. Charges, traps and the order bench-eval keeps stay exactly as today.

      Already decided: [decide.assign-order] (the store is last: an arithmetic trap adds and charges no key) and the key's cell charge at the store (bench-ir lower/place.rs, `split_own_entry`, `flush_inserts`, and `hold`/`settle` for several defaults in one walk); every change is held to bench-eval by the parity harness and the pass runner's sweep, with no block live after a result is read.

      Seams: crates/bench-ir/src/lower/place.rs (how the default place is lowered) and crates/bench-lir/src/lower/maps.rs and map_fn.rs (`map_find`, `map_slot`). Whether the fusion belongs in bench-ir's lowering, in bench-lir's, or as a LIR pass is the builder's call: the IR knows the place and the key, the LIR knows the calls.

      Risks: a key the default adds before the arithmetic traps would be a key bench-eval does not add; the counts on a cut budget catch it only if a test traps between the two (add one per order constraint). A copy-on-write copy made by the uniqueness test between the lookup and the store must keep the position valid (it does today: a copy keeps insertion order).

      Tier: Opus (the assignment order and the budget's counts).
    criteria:
      - "scripts/lir-counts on peg-F at 400 statements shows map_find_9 at 100 calls a statement or fewer (from 292.6), with the instrumented run agreeing with LirEngine"
      - "Tests trap in the default's arithmetic and on a budget cut one short at each lookup and store, and agree with bench-eval with no block live (cargo test -p bench-lir)"
      - "The parity harness, the pass runner's corpus sweep, the ports and the 200 fast progen seeds pass"

  - title: "bench-lir maps: map_slot hashes a key once, and the index grows from the hashes it holds"
    ref: hash-once
    desc: |
      Why: compiled PEG's memo pays its keys' hash three times on each miss, and every index rebuild hashes every key again. Per statement at 400 (scripts/lir-counts): `st.memo[key]` finds (52, mostly misses); on a miss (45.5) `map_slot_8` calls `map_find_8` again, misses again, and hashes the key a third time to insert it; `rt_index_put` runs 127.5 times, about 82 of them rebuilding the index (13 rebuilds over 800 statements), each after hashing the entry's key again although the old index holds every slot's hash. In V8's profile at 800 statements `map_find_8` is 6.4 to 7.6% of samples and `map_index_8` 2.6 to 3.4%. Bound: about 3.4% plus half of 7.6%; likely half of that. Evidence: project/2026-12-06-compiled-bench-reprofile.md, answers (a) and (b).

      What: `map_slot` computes a key's hash once and, when the key is missing, inserts at the empty slot its own probe found; a rebuild reads each entry's hash from the index it replaces (or the index grows in place before it is half full) instead of hashing the keys again. Behavior is unchanged: the same positions, insertion order, counts and frees.

      Already decided: the index is a raw block of `[hash][position + 1]` pairs, open addressing with linear probing, at most half full, built lazily past 8 entries, never in an immortal constant map, dropped by a copy and a removal (crates/bench-lir/README.md, "Maps, sets and Bytes" and Decisions). The hash is murmur3's 32-bit mix (Decisions).

      Seams: crates/bench-lir/src/lower/map_fn.rs (`map_find`, `map_slot`, `map_index`, `rt_index_put`), tests/it/lower_maps.rs.

      Out of scope: the key hash itself (not the cost: a memo find costs 4 to 5 times a stats find with the same string hash); interning strings.

      Tier: Sonnet.
    criteria:
      - "scripts/lir-counts on PEG at 400 statements shows str_hash at 345 calls a statement or fewer (from 465.5), with the instrumented run agreeing with LirEngine"
      - "tests/it/lower_maps.rs passes, including keys past the index threshold, growth, removal and copy-on-write, and the parity harness and progen seeds pass"
      - "PEG's time before and after is recorded with its command and uptime, steady-state if the steady leaf has landed"

  - title: "Size what FM's generated code spends besides sin: index checks, uniqueness tests, int widening and ticks"
    ref: fm-spike
    labels: [planning]
    desc: |
      Why: with `sin` replaced in both (scripts/peg-profile/fm-variants.mjs, variant N, and its twin fm-N.js), compiled FM takes 34 to 52 ns a sample against JavaScript's 14 to 21: about 2x for the same arithmetic. Three candidate passes applied by hand (variants P, R, E) take at most 7% off, the samples list's push 4 to 11%, checks and charges up to 5%. Most of the gap is not attributed. The LIR of each operator step shows 13 index checks, 6 uniqueness tests, every `int` operation widened to i64 and range-checked (comparisons too), and a tick. Evidence: project/2026-12-06-compiled-bench-reprofile.md, sections "FM" and answer (d).

      What: a short findings note that prices each of those by an experiment build that leaves it out (as scripts/lir-counts/rc-experiment.patch sized reference counting: a patch applied, built into its own target dir, reverted, never committed), timed steady-state on `fm-N.bench` and `fm.bench`, and proposes the leaves that pay, each tied to its figure, in a tasks block. Also read what V8 makes of the inner loop if a figure stays unexplained.

      Out of scope: building any pass; `sin` (about 1.25x V8's native `Math.sin`, the price of bench-math being the same everywhere).

      Tier: Opus (discovery).
    criteria:
      - "A dated doc records each candidate's share of FM's non-sin time, with commands and uptime"
      - "It proposes the next leaves in a tasks block, or says none pays and why"
```
