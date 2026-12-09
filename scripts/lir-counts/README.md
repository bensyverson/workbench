# lir-counts: what compiled Bench's generated code does, counted

Counts, for one Bench function compiled by bench-lir (after the default pass pipeline, the program bench-wasm encodes), how many times each LIR function is called and how many times each `dup`, `drop`, `alloc` and `unique` runs, by function, heap type and site, and whether a `dup` or `drop` was given null or an immortal constant. Counts answer "which values, which call sites" where a V8 profile only gives time per function. Also here: throwaway patches and the scripts that time them, which size a pass before anyone builds it (reference counting, leaf `FqoENH`; FM's checks, uniqueness tests and int widening, leaf `YndkFZ`). Written for [the passes plan](../../project/2026-12-06-bench-lir-passes-plan.md) (leaf `FqoENH`). Nothing here changes the product.

## Tools

| File | Does |
|---|---|
| [`src/main.rs`](src/main.rs) `lir-counts <file.bench> <fn> <args JSON \| @file> [--per N] [--top N] [--lowering] [--print <file>]` | lowers `fn`, instruments a copy of the LIR (a call of a counting import before each counted statement and at each generated function's entry; a runtime `rt_` function is counted at its call sites), runs it on the LIR interpreter, and prints the counts divided by `--per` (e.g. the statement count). `--lowering` leaves `inline-rc` out of the pipeline: since that pass every `dup`, `drop` and `unique` is inline code, so the counts of what the lowering emits need it (leaf `MbfPxK`); `--print` writes the counted program's LIR text. It first runs the uninstrumented program on bench-lir's `LirEngine` and prints whether the instrumented run gave the same value and counts: if not, the figures are flagged untrustworthy. Its own Cargo workspace |
| [`rc-experiment.patch`](rc-experiment.patch) | an experiment, never to be committed: `bench_wasm::EXPERIMENT` bits the interp-speed wasm runner sets from `set_strip(bits)`'s high bits. 1: leave every `dup` and `drop` out (an upper bound on reference counting's cost; nothing is freed); 2: leave out a `drop` of a local known to be 0 in its statement list; 4: inline the fast paths of `dup` and `drop` (a count above 1 changes in place; only a count of 1 calls `rt_drop`); 8: inline `unique`'s (a count of 1 is the value itself) |
| [`time-exp.mjs`](time-exp.mjs) | `scripts/peg-profile/time-variant.mjs` with `RUNNER=<wasm>` and `EXP=<bits>` from the environment, and `STRIP=<0-3>` (`bench_wasm::Strip`: 1 checked arithmetic, 2 the budget's charges, 3 both; any runner), which times a stripped module in a process of its own; steady state (`--no-liftoff`) unless `--liftoff`, and the line names the mode |
| [`fm-experiment.patch`](fm-experiment.patch) | an experiment, never to be committed (leaf `YndkFZ`): `bench_lir::EXPERIMENT` bits the interp-speed wasm runner sets from `set_strip(bits)`'s high bits, as `rc-experiment.patch` does. 1: leave out each index check (the length load, the compare and the `trap_if index`); 2: leave out each inline uniqueness test (the count load, the compare and the `if` whose other arm calls `rt_unique_<h>`); 32: keep the test but trap instead of copying; 4: compare two `int`s of one signedness in `i32` instead of widening both to `i64`; 8: `int` (`i32`) `+`, `-`, `*` in `i32` unchecked; 16: `+` and `-` in `i32` with a sign-bit overflow check. 1, 2 and 32 are in bench-wasm's encoder, 4, 8 and 16 in bench-lir's lowering (`WB_EXP=<bits> wb bench lir` shows them). The runner exports `exp_hits` (index checks left out, and uniqueness tests above bit 16) |
| [`exp-hits.mjs`](exp-hits.mjs) | `EXP=<bits> node exp-hits.mjs <file.bench> <fn> <args>`: one run on the experiment runner, with what the encoder left out and the result (it must equal `EXP=0`'s) |
| [`fm-rounds.mjs`](fm-rounds.mjs) `<rounds> <large s> <label>=<file>:<EXP>:<STRIP>[:<node flags>] ...` | interleaved rounds of FM's `voice` under any mix of files, experiment bits, `STRIP` bits and node flags (`--no-wasm-inlining`), each in its own process, order rotated each round, `uptime` per round, ratios to the first setting of each file, then medians and minimums |
| [`rounds.sh`](rounds.sh) `peg <dir> <bits>...` or `fm - <bits>...` | four interleaved rounds of the workload under each setting, with `uptime` per round |

`made by` names what last wrote the counted local in the same statement list: `outside` is a parameter or a local of an enclosing block, `load +N` a field or item read, `move lN` a copy, `call f` a call's result.

## Run

```sh
cargo build --release --manifest-path scripts/lir-counts/Cargo.toml --target-dir target/lir-counts
node scripts/peg-profile/variants.mjs /tmp/peg                       # peg-base.bench and args-<n>.json
target/lir-counts/release/lir-counts /tmp/peg/peg-base.bench pegWork @/tmp/peg/args-400.json --per 400 --top 40
target/lir-counts/release/lir-counts scripts/interp-speed/fm.bench voice '[220.0, 0.1, 44100.0]' --per 4410

# Sizing a pass (an experiment build in its own target dir; revert the patch afterwards):
git apply scripts/lir-counts/rc-experiment.patch
cargo build --release --target wasm32-unknown-unknown \
  --manifest-path scripts/interp-speed/wasm-runner/Cargo.toml --target-dir target/interp-speed-exp
zsh scripts/lir-counts/rounds.sh peg /tmp/peg 0 1 2 4 6 12
zsh scripts/lir-counts/rounds.sh fm - 0 4 8 12
git apply -R scripts/lir-counts/rc-experiment.patch
```

FM's generated code besides `sin` (leaf `YndkFZ`; the variants came from `scripts/peg-profile/fm-variants.mjs`, deleted 2026-12-09, last commit holding it `f17fc1ef`):

```sh
git apply scripts/lir-counts/fm-experiment.patch
cargo build --release --target wasm32-unknown-unknown \
  --manifest-path scripts/interp-speed/wasm-runner/Cargo.toml --target-dir target/interp-speed-exp
EXP=3 node scripts/lir-counts/exp-hits.mjs <dir>/fm-N.bench voice '[220.0, 2.0, 44100.0]'
node scripts/lir-counts/fm-rounds.mjs 7 20.0 base=<dir>/fm-N.bench:0: uniq=<dir>/fm-N.bench:2: tick=<dir>/fm-N.bench:0:2
git apply -R scripts/lir-counts/fm-experiment.patch
```

The recorded results are in the plan, section "The evidence", and for FM in [the FM findings](../../project/2026-12-06-fm-generated-code-costs.md).

## Traps

- **The instrumented run fails with "no import lir_count" while writing the arguments** → the codec calls `rt_alloc` with no imports; the tool never instruments the allocator, so keep any new count out of `rt_alloc` and `rt_alloc_raw`. (confirmed 2026-12-06)
- **Absolute times move with the machine's load** → compare settings within one `rounds.sh` run, as its rounds interleave them. (confirmed 2026-12-06)
- **Compiled samples spread 15 to 30%** → V8 is tiering the runner up (`--liftoff`); the default now times the steady state, so a spread over 5% at a load average under 10 is news. (confirmed 2026-12-06)
- **`generated code: dup 0, drop 0` though the program counts** → inline-rc expanded them into inline code (they are no longer statements); pass `--lowering` to count what the lowering emits. (confirmed 2026-12-06)
