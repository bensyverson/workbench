# scripts/parity: JS references as goldens for the Rust crates

While the JS kit and the Rust core both exist, a JS reference is the oracle: this script runs it over a small corpus and writes its answers as JSON under `crates/<crate>/tests/golden/`, and a Rust test reads them ([the plan](../../project/2026-12-04-rust-core-migration-plan.md), "Parity while both exist"). The goldens are committed. Regenerating one is a deliberate act with a diff to read; when a JS reference retires, its goldens stay as frozen fixtures (`bench-parse`'s did, 2026-12-04: its job is gone and the goldens are edited by hand or not at all).

```sh
node scripts/parity/parity.js            # write every golden
node scripts/parity/parity.js rng        # one job
node scripts/parity/parity.js --check    # compare, write nothing, exit 1 if a golden is stale
cargo test -p wb-base --test it parity      # the Rust side
cargo test -p bench-syntax --test it golden               # reads the frozen bench-parse goldens (below)
cargo test -p wb-package --test it golden                 # hashes, zip bytes and bundle text
cargo test -p wb-panel --test it golden                   # the panel solver's boxes, problems and report lines
```

## Jobs

| Job | JS reference | Golden | Read by |
|---|---|---|---|
| `canonical` | `canonical` and `sha256` from [kit/build](../../kit/build/README.md), over 11 inputs (key sorting by UTF-16 unit, number layouts, escapes, non-finite numbers, nested values) | `crates/wb-base/tests/golden/canonical.json`: `[{ name, input, canonical, sha256 }]` | `crates/wb-base/tests/it/parity.rs` |
| `rng` | `random` (mulberry32) from `scripts/bench-port/checker/random.js`, 16 draws for each of 5 seeds | `crates/wb-base/tests/golden/rng.json`: `[{ seed, next: [u32 ...] }]` | `crates/wb-base/tests/it/parity.rs` |
| `bench-parse` (**retired 2026-12-04, goldens frozen**) | `parseBench` from the JS parser that was in `kit/bench`, over (1) every `.bench` file under `scripts/bench-lang-trial/legs`, (2) the source strings that parser's own tests gave it or `lex`, (3) 4,000 mutants of those sources (seed 12345, mulberry32). The JS parser, its tests and the job's script are deleted; no command regenerates the goldens | `crates/bench-syntax/tests/golden/`: `corpus.json` `[{ path, source: sha256 of the file, dump: sha256 of the canonical dump }]`; `test-strings.json` `[{ source, dump: canonical text }]`; `mutants.json` `{ seed, count, hashes: [sha256 or null] }`. **Frozen fixtures**: a change to the Rust parser's output changes a golden by hand, with a written reason | `crates/bench-syntax/tests/it/golden.rs` |
| `bench-ports` | the three trial tasks' JS originals: Lens Bench's `optics/` (geometry, paraxial, trace, setup) over the six example lenses and three edge prescriptions, 1,360 raw and 1,824 aimed rays; the playground's `runParse` and `lineCol` over every sample grammar and sample (cut, and under a tiny budget); `evaluateCalc` over its samples, one program per message and hand-built trees | `crates/bench-eval/tests/golden/ports-{optics,peg,calc,peg-big}.json`: numbers as text (`nan`, `inf`, `-0` survive), results flattened to number lists | `crates/bench-eval/tests/it/ports.rs` |
| `package` | `hashText`, `contentKey` and `writeBundle` from [kit/package](../../kit/package/README.md), and `zipStored` and `crc32` from [kit/zip](../../kit/zip/README.md): 6 hashed contents (text, a BOM, bytes that are not UTF-8), 5 content keys (order, manifest spacing, UTF-16 path order), 7 archives and 11 refused entry lists, 5 bundles (binary file, escapes, path order) | `crates/wb-package/tests/golden/`: `hash.json` `{ hashes, keys }`, `zip.json` `{ crc32, zips, refused }`, `bundle.json` `[{ name, files, bundle }]`; bytes are `{ text }` or `{ base64 }` | `crates/wb-package/tests/it/golden.rs` |
| `panel` | `ui`, `inspect`, `report` and `sendsOf` from [kit/panel](../../kit/panel/README.md), and `textWidth`, `wrap`, `truncate`, `unmeasured` and `graphemes` from its `measure.js`: 207 hand-written trees (the solve, problems, report, pieces, limits and hostile tests' inputs, every G code, every send shape), 360 seeded trees in small cells and 150 with every prop in play, each a call tree written as data with a cell; 64 strings measured at nine widths | `crates/wb-panel/tests/golden/`: `panel.json` `[{ name, input, sends, throws, cell, root or rootSha256, diagnostics, problems, report: { lines or linesSha256, clean } }]` (the seeded trees keep only hashes of root and report lines), `measure.json` `[{ text, graphemes, width, unmeasured, wraps, truncates }]` | `crates/wb-panel/tests/it/golden.rs` |
| `ihash` | the fields Dialect's `ihash` (`INTRINSICS.ihash.ref`, kit/dialects/fields) over 1,356 inputs: edge words and seeded ones (seed 20261207, `scripts/bench-port/checker/random.js`) | `crates/bench-gpu/tests/golden/ihash.json`: `[{ x, y, s, out }]`, `out` the reference's f64 | `crates/bench-gpu/tests/it/shade.rs` (rounds `out` to f32; the `shade` package's `ihash` must match bit for bit) |
| `grips` | `gripValue` from [kit/page](../../kit/page/README.md)'s `grips.js` over the cases of its test file and the corners of each kind (34 drags: translate, length, rotate, scale; clamp, whole, step, Alt, float noise), and `roundNumber` from `round.js` (16 cases) | `crates/wb-ui/tests/golden/grips.json`: `{ drags: [{ name, drag, value }], rounds: [{ name, n, step, min, max, value }] }`; read bit for bit | `crates/wb-ui/tests/it/grips/golden.rs` |
| `playground` | the JavaScript playground's `analyze` (`examples/gallery/playground/langplay/analyze.js`, the one function its runtime calls) over every starter example (37), the view settings (depth, folding, a chosen node), empty and blank texts, CRLF, tabs, emoji, long lines, each kind of grammar mistake, nesting and each evaluator's messages (about 130 cases, the page's `text` hook's output beside each); long lists are kept as their length and the digest of their canonical text | `crates/wb-core/tests/golden/playground.json`: `[{ name, language, example, grammar, source, depth, fold, selected, edge?, analysis, text }]`; `edge` marks a case whose answer the host's limits (372 calls, 10,000,000 steps) change in the Bench playground: `nesting` and `recursion` | `crates/wb-core/tests/it/playground.rs` (the Bench playground, `examples/playground`, run headless on the same inputs) |

A *dump* (in the frozen `bench-parse` goldens) is `canonical(parseBench(src))`: `{ ok, tree, diagnostics }` with every node's `range` and `loc`. The corpus holds only hashes because its full dumps are about 6 MB. A `null` mutant hash, and a test string left out, mean the JS result holds something a Rust string cannot say: a lone surrogate, a range past the end of the source, or an astral character reported as two lone halves (`jsQuirk` in the deleted `bench-parse.js`). The job prints how many it left out.

`panel-tables.mjs` is not a job: it writes `crates/wb-panel/src/tables.rs` (the Unicode ranges `kit/panel/measure.js` asks V8 about) and takes `--check`. Rerun it, and the `panel` job, when Node's Unicode data changes.

## Adding a job

1. Add an entry to `JOBS` in `parity.js`: the golden's path and a `make()` that returns plain JSON data from the JS reference (or `files()`, which returns data by path, for a job that writes several goldens).
2. Write the Rust test first and watch it fail, then generate the golden and commit it with the code.
3. Keep a golden's inputs as text the Rust side reads itself (a `parse` call on the `input` field, say), so the test checks the reader as well as the writer.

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

- **A golden changes in a diff you did not expect** → the JS reference changed, or the corpus did. Read the diff before committing; the Rust test failing afterward is the signal, not the fix. (confirmed 2026-12-04)
- **`input` fields are JavaScript literals evaluated with `new Function`** → keep them to JSON plus `NaN`, `Infinity` and `-Infinity`, which both readers accept; the script is trusted input, never point it at outside text. (confirmed 2026-12-04)
- **`math-goldens.mjs --v8-check` shows 99.x% exact, not 100** → expected: V8 on arm64 fuses multiply-adds, the goldens do not; only a result more than 1 ulp away is a failure. (confirmed 2026-12-04)
- **`2 ** -0.5` in a stock V8 differs from bench-math's `pow`** → V8's default pow is the platform's `std::pow`; the goldens are V8's fdlibm pow (`--no-use-std-math-pow`). (confirmed 2026-12-04)
