# peg-profile: where compiled PEG's time goes

> **JS twins removed 2026-12-09** (`fm-js.mjs`, `fm-variants.mjs` timed `interp-speed/fm.js`, deleted with the JS kit; last commit holding them `f17fc1ef`). The Bench-side scripts stay.

Attributes the compiled engine's time on interp-speed's `peg` workload (the PEG port parsing a generated program) by timing source variants that each remove one suspected cost, by counting bridged calls and copies on the LIR engine, and by pricing the primitive bridge with micro-benchmarks. Written for [the compiler-toolkit study](../../project/2026-12-06-compiler-toolkit-study.md) (leaf `hmeV71`). Nothing here changes the product: the variants edit a copy of the port.

## Tools

| File | Does |
|---|---|
| [`variants.mjs`](variants.mjs) `<out dir>` | writes `peg-<v>.bench` (the port plus `scripts/interp-speed/peg-driver.bench`, as `time.mjs` builds it) for each variant, and `args-<n>.json` for n = 10 to 800 statements |
| [`time-variant.mjs`](time-variant.mjs) `<file> <fn> <args small> <args large> <units small> <units large> [--samples N] [--depth N] [--liftoff]` | one function compiled (`--engine wasm` in the interp-speed wasm runner; `RUNNER=<runner.wasm>` names another), timed as `time.mjs` does: the difference of the medians over the difference in units, in V8's steady state (`--no-liftoff`) unless `--liftoff`, and the line names the mode; `@<path>` reads the arguments from a file |
| [`micro.bench`](micro.bench) | `native` (a loop), `bridged` (the same loop calling `endsWith` on two constants, a primitive still bridged, which the bridge remembers by address; it was `startsWith` until that went native, leaf `3C9XR8`), `bridgedDyn(s, p, n)` (the same with both strings given as arguments, read each call), `sliceBig(len, n)` (n bridged two-item slices of a len-item list); `wideCalls(depth)` and `narrowCalls(depth)` (2^(depth+1) - 1 recursive calls, with parseExpr's parameter shape, a record of seven fields and a list `inout` and a context record, against a two-field record alone: the price of a call's flattened `inout` state, leaf `zLuoKO`) |
| [`fm-variants.mjs`](fm-variants.mjs) `<out dir>` | writes `fm-<v>.bench`, source variants of `scripts/interp-speed/fm.bench` that each do by hand what a candidate pass would (`P` one field read from a list item, `R` each item read and written once, `E` an `inout` item through a local, `PRE` all three), and `N` with no `sin` (the phase times 0.1), with its JavaScript twin `fm-N.js`, and `NL`, `N` with the samples counted instead of pushed; every variant but `N` and `NL` returns the base's result |
| [`fm-js.mjs`](fm-js.mjs) `<fm-N.js> [rounds]` | JavaScript's warm time a sample of `scripts/interp-speed/fm.js` and of a twin (`fm-N.js`), as `time.mjs` times its JS row, in interleaved rounds; then the twin's result |
| [`interleave.sh`](interleave.sh) `[--liftoff] <rounds> <fn> <small> <large> <units small> <units large> <file>...` | interleaved rounds of several files' timings (`scripts/lir-counts/time-exp.mjs`, 7 samples each), with `uptime` per round; steady state by default, `--liftoff` for V8's own tiering (Traps) |
| [`cpuprof-groups.mjs`](cpuprof-groups.mjs) `<file.cpuprofile> [N]` | a V8 profile's self time grouped into the generated module (found by the name section, `parseExpr#12`, or by its `wasm://wasm/<hash>` url), the bridge (codec and memory access, layout, Rust's allocator, the primitive), the math imports (bench-math's `sin` and the rest, which counted as "other" before 2026-12-06, leaf `zLuoKO`), the front end, and the rest; then the top N functions. A bridge-group sample whose nearest named caller is the compile (check, IR lowering, LIR lowering, encoding) counts as the front end: before 2026-12-06 (leaf `FqoENH`) it counted as the bridge, which overstated the bridge once few calls were bridged |
| [`counters/`](counters/) `peg-counters <dir> <variant> <n>...` | the variant on the LIR engine: each default pass's time and size effect (`pass::size` before and after); wall time on the LIR and IR interpreters, bridged calls per primitive, copies, the widest frames and the primitive table, the encoded module's size with and without its name section; writes the IR and LIR text beside the inputs (`wb bench ir` and `wb bench lir` print the same text for any file). Its own Cargo workspace, like `interp-speed/wasm-runner` |
| [`run.sh`](run.sh) `<out dir> [samples]` | the recorded run: every variant at 20 and 400 statements, then the micro-benchmarks, with `uptime` |

| Variant | Removes |
|---|---|
| `base` | nothing: the port as timed |
| `A` | the literal test's bridged `slice` of the whole input (`c.units.slice(i, i + want.count) == want` becomes a unit-by-unit loop) |
| `B` | `truncate`'s bridged `slice` of a `[Node]` (becomes `removeLast` in a loop, native) |
| `C` | a literal's failure text when `noteFail` would drop it |
| `D` | the widest arm of `parseExpr` (`.ref`), moved to its own function: 742 locals become 494 |
| `F` | nothing: each of the `.ref` arm's three stat updates (`statOf` then `st.stats[name] = x.with(...)`) is written as one place change, `st.stats[name, default: <statOf's fallback>].<field> += 1` (leaf `zLuoKO`: it costs one more lookup, not one fewer; see the re-profile doc) |
| `AB`, `AC`, `ABC`, `ABD` | combinations |

Every variant returns the same `{nodes, steps, memoHits}` as the port; `time-variant.mjs` prints it.

## Run

```sh
cargo build --release --target wasm32-unknown-unknown \
  --manifest-path scripts/interp-speed/wasm-runner/Cargo.toml --target-dir target/interp-speed
zsh scripts/peg-profile/run.sh /tmp/peg-profile 3
cargo build --release --manifest-path scripts/peg-profile/counters/Cargo.toml --target-dir target/peg-profile
target/peg-profile/release/peg-counters /tmp/peg-profile base 20 50 100 200 400
node --cpu-prof --cpu-prof-interval 50 --cpu-prof-dir /tmp/peg-prof scripts/peg-profile/time-variant.mjs \
  /tmp/peg-profile/peg-AB.bench pegWork @/tmp/peg-profile/args-400.json @/tmp/peg-profile/args-400.json 400 400 --samples 5 --depth 100
node scripts/peg-profile/cpuprof-groups.mjs /tmp/peg-prof/*.cpuprofile
```

(The profiled run uses the same size twice, so its per-unit figure is meaningless; only the profile is read.)

The recorded results are in the study doc, section "The PEG slowdown".

## Traps

- **A variant fails to check** → the port changed under a `rep()` string; `variants.mjs` throws naming the missing text. Update the replacement, keeping the variant's result equal to the port's. (confirmed 2026-12-06)
- **`cargo build` in `counters/` leaves a `target/` inside `scripts/`** → always pass `--target-dir target/peg-profile`. (confirmed 2026-12-06)
- **Absolute times move with the machine's load** → compare variants within one run and record `uptime`, as interp-speed's README says. (confirmed 2026-12-06)
- **Compiled samples spread 15 to 30%, or a short large size reads twice as slow** → V8 is still tiering the runner up from its baseline compiler; that is `--liftoff`. The default is steady state (`--no-liftoff`, set by running the tool again under it; the first call pays about 2.5 s), but a profile (`--cpu-prof`) must use `--liftoff`, or the compile is most of it. (confirmed 2026-12-06)
