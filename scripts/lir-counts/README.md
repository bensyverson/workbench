# lir-counts: what compiled Bench's generated code does, counted

Counts, for one Bench function compiled by bench-lir (after the default pass pipeline, the program bench-wasm encodes), how many times each LIR function is called and how many times each `dup`, `drop`, `alloc` and `unique` runs, by function, heap type and site, and whether a `dup` or `drop` was given null or an immortal constant. Counts answer "which values, which call sites" where a V8 profile only gives time per function. Also here: a throwaway patch and two scripts that size a reference-counting pass before anyone builds it. Written for [the passes plan](../../project/2026-12-06-bench-lir-passes-plan.md) (leaf `FqoENH`). Nothing here changes the product.

## Tools

| File | Does |
|---|---|
| [`src/main.rs`](src/main.rs) `lir-counts <file.bench> <fn> <args JSON \| @file> [--per N] [--top N] [--lowering] [--print <file>]` | lowers `fn`, instruments a copy of the LIR (a call of a counting import before each counted statement and at each generated function's entry; a runtime `rt_` function is counted at its call sites), runs it on the LIR interpreter, and prints the counts divided by `--per` (e.g. the statement count). `--lowering` leaves `inline-rc` out of the pipeline: since that pass every `dup`, `drop` and `unique` is inline code, so the counts of what the lowering emits need it (leaf `MbfPxK`); `--print` writes the counted program's LIR text. It first runs the uninstrumented program on bench-lir's `LirEngine` and prints whether the instrumented run gave the same value and counts: if not, the figures are flagged untrustworthy. Its own Cargo workspace |
| [`rc-experiment.patch`](rc-experiment.patch) | an experiment, never to be committed: `bench_wasm::EXPERIMENT` bits the interp-speed wasm runner sets from `set_strip(bits)`'s high bits. 1: leave every `dup` and `drop` out (an upper bound on reference counting's cost; nothing is freed); 2: leave out a `drop` of a local known to be 0 in its statement list; 4: inline the fast paths of `dup` and `drop` (a count above 1 changes in place; only a count of 1 calls `rt_drop`); 8: inline `unique`'s (a count of 1 is the value itself) |
| [`time-exp.mjs`](time-exp.mjs) | `scripts/peg-profile/time-variant.mjs` with `RUNNER=<wasm>` and `EXP=<bits>` from the environment, and `STRIP=<0-3>` (`bench_wasm::Strip`: 1 checked arithmetic, 2 the budget's charges, 3 both; any runner), which times a stripped module in a process of its own; steady state (`--no-liftoff`) unless `--liftoff`, and the line names the mode |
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

The recorded results are in the plan, section "The evidence".

## Traps

- **The instrumented run fails with "no import lir_count" while writing the arguments** → the codec calls `rt_alloc` with no imports; the tool never instruments the allocator, so keep any new count out of `rt_alloc` and `rt_alloc_raw`. (confirmed 2026-12-06)
- **Absolute times move with the machine's load** → compare settings within one `rounds.sh` run, as its rounds interleave them. (confirmed 2026-12-06)
- **Compiled samples spread 15 to 30%** → V8 is tiering the runner up (`--liftoff`); the default now times the steady state, so a spread over 5% at a load average under 10 is news. (confirmed 2026-12-06)
- **`generated code: dup 0, drop 0` though the program counts** → inline-rc expanded them into inline code (they are no longer statements); pass `--lowering` to count what the lowering emits. (confirmed 2026-12-06)
