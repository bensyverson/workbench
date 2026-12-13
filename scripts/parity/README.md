# scripts/parity: the goldens of the retired JS references, and the generators that remain

The JavaScript kit (last commit holding it: `f17fc1ef`) was the oracle for the Rust crates while both existed: a script here ran a JS reference over a corpus and wrote its answers as JSON under `crates/<crate>/tests/golden/`, and a Rust test read them. The kit and those writers are deleted. **The goldens stay as frozen fixtures, the parity record**: a change to one is made by hand, with a written reason, and no script regenerates it. `git show f17fc1ef:scripts/parity/README.md` has each job's inputs.

| Golden (frozen) | Read by |
|---|---|
| `crates/wb-base/tests/golden/{canonical,rng}.json` | `crates/wb-base/tests/it/parity.rs` |
| `crates/bench-syntax/tests/golden/` | `crates/bench-syntax/tests/it/golden.rs` |
| `crates/bench-eval/tests/golden/ports-*.json` | `crates/bench-eval/tests/it/ports.rs` |
| `crates/wb-package/tests/golden/{hash,zip,bundle}.json` | `crates/wb-package/tests/it/golden.rs` |
| `crates/wb-panel/tests/golden/{panel,measure}.json` | `crates/wb-panel/tests/it/golden.rs` |
| `crates/wb-ui/tests/golden/grips.json` | `crates/wb-ui/tests/it/grips/golden.rs` |
| `crates/bench-gpu/tests/golden/ihash.json` | `crates/bench-gpu/tests/it/shade.rs` |
| `crates/wb-core/tests/golden/` (playground) | `crates/wb-core/tests/it/playground.rs` |

## What still runs

`panel-tables.mjs` writes `crates/wb-panel/src/tables.rs` from V8's Unicode data (the covered ranges are copied into the script from the retired JS panel module); `node scripts/parity/panel-tables.mjs --check` compares. Rerun it after a Node upgrade (see wb-panel's README). `math-goldens.mjs` and `math-oracle/` below write `crates/bench-math`'s goldens.

`rebless-panel-golden.mjs [--write]` is the one sanctioned way to move `panel.json` when the text bound (`crates/wb-panel/src/measure.rs`) changes on purpose: it runs the Rust panel over every case (the `writes_panel_answers_for_rebless` tool in `golden.rs`), keeps the file's formatting, and changes only cases whose answer moved, stopping if a changed case holds no emoji, pictograph, fallback glyph or loose mark. Without `--write` it only prints the table; the written reason goes in wb-panel's README. Last run 2026-12-12 (`fb4c6e6e`): 138 cases.

## bench-math: an exact oracle, with V8 as a cross-check

`crates/bench-math`'s goldens do not come from a JS reference (V8's own bits depend on the CPU) but from [`math-oracle/`](math-oracle/README.md): V8 14.6.202.34's `ieee754.cc`, unchanged, compiled with `-ffp-contract=off`. `math-goldens.mjs` writes the seeded sample, replays the goldens through a wasm build, and cross-checks V8 itself.

```sh
S=$(mktemp -d)
node scripts/parity/math-goldens.mjs --sample $S/args                      # the seeded sample
scripts/parity/math-oracle/build.sh $S/oracle                              # clang++ the oracle
$S/oracle $S/args crates/bench-math/tests/golden                           # write the goldens
cargo build -p bench-math --example wasm_eval --target wasm32-unknown-unknown --profile wasm-dev
node scripts/parity/math-goldens.mjs --wasm target/wasm32-unknown-unknown/wasm-dev/examples/wasm_eval.wasm
node scripts/parity/math-goldens.mjs --v8-check                            # not a gate: V8 within 1 ulp, exact fraction printed
```

- `--wasm` exits 1 on any mismatch; `--v8-check` exits 1 only if V8 is more than 1 ulp from a golden. On Apple silicon about 99.9% of cases are exact (the rest are the fused multiply-adds clang puts into V8 there); `pow` is compared against V8 with `--no-use-std-math-pow` set from inside the script.

## Traps

- **A golden changes in a diff you did not expect** → the JS references are retired and no script regenerates these goldens (only `math-goldens.mjs`, via the oracle), so someone edited one by hand or reran the oracle. Read the diff and the written reason before committing; the Rust test failing afterward is the signal, not the fix. (confirmed 2026-12-04)
- **`input` fields are JavaScript literals evaluated with `new Function`** → keep them to JSON plus `NaN`, `Infinity` and `-Infinity`, which both readers accept; the script is trusted input, never point it at outside text. (confirmed 2026-12-04)
- **`math-goldens.mjs --v8-check` shows 99.x% exact, not 100** → expected: V8 on arm64 fuses multiply-adds, the goldens do not; only a result more than 1 ulp away is a failure. (confirmed 2026-12-04)
- **`2 ** -0.5` in a stock V8 differs from bench-math's `pow`** → V8's default pow is the platform's `std::pow`; the goldens are V8's fdlibm pow (`--no-use-std-math-pow`). (confirmed 2026-12-04)
