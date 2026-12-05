# Bench ports findings: three trial ports run and match their JavaScript originals

Leaf u4I3xT, 2026-12-04 (ports47). The best leg's port of each trial task was fixed to [LANGUAGE.md](../kit/bench/LANGUAGE.md), run by `bench-eval`, and compared with answers the JS originals wrote. Result: **all three match**; no bug in `bench-check` or `bench-eval` was found; one interpreter limit needs a ruling (below).

## What ran

| Port (source leg) | Now at | Original | Cases | Result |
|---|---|---|---|---|
| optics (`legs/round7/optics-sonnet`) | `crates/bench-eval/tests/ports/optics.bench` | `examples/gallery/lens-bench/lensbench/optics/{geometry,paraxial,trace,setup}.js` | 1,360 raw rays, 1,824 aimed rays (6 example lenses, 3 field points, 3 wavelengths, 19-point pupil; finite objects at the d line), 36 catalog rows, 41 code indexes, 64 sags, 32 first-order results, 9 prescriptions' systems and problems | raw rays and everything but the aimed rays: bit for bit; aimed rays: all 1,824 bit-identical too (largest relative difference 0) |
| PEG runner (`legs/round5/bench-haiku`) | `.../tests/ports/peg.bench` | `playground/langplay/peg-run.js`, `analyze.js` (the parse part) | 182 cases over 9 grammars (the 6 sample languages' grammars and 3 of mine): every sample source, each cut at 30% and 70%, each under a 150-step budget, 17 odd texts (CR LF, tabs, astral characters, empty) at full and 5-step budgets; 55 parse, 93 syntax errors, 34 give up; plus one 3,000,000-step run (prerelease) | trees, steps, memo hits, per-rule stats, syntax errors (index, message, expected list, found), gave-up messages, and `parseInto`'s fields (line, column, line text, caret): all equal, exact |
| calculator (`legs/round4/bench-sonnet`) | `.../tests/ports/calc.bench` | `playground/langplay/eval-calc.js`, `evalkit.js` | 57 cases: the calc samples that parse, programs for each message, number printing, `^` and the limits, and 8 hand-built trees (33 evaluate, 24 fail) | ok, message, value and value line: all equal, exact, except one known divergence (below) |

Where the ports live: `crates/bench-eval/tests/ports/`, beside the Rust test that reads them (`tests/ports.rs`) and the goldens (`tests/golden/ports-*.json`). `scripts/bench-lang-trial/legs/` is the trial's frozen record (and `bench-check`'s corpus test checks those files as they were written, with the PEG leg's three refusals), so the fixed sources go where a test can own them. Goldens come from a new `scripts/parity` job, `bench-ports` (`node scripts/parity/parity.js bench-ports`, `--check` for staleness), as the parity README prescribes.

## Changes each port needed (the size of the fix)

- **optics: none.** The round-7 Sonnet port checked clean and ran right: not one character changed. (Its own `DIFFERS` notes stand: `Number(<text>)` forms beyond decimals, a missing stop traps instead of a `TypeError`, a catalog map's order.)
- **PEG: three one-line rewrites**, all already listed in `crates/bench-check/README.md`'s corpus table, and `wb bench check` agreed (14 findings before, none after).
  1. Line 7, `let CR: String = String([Char(13)])` became `let CR: String = "\r"` (`Char(<n>)` gives `Char?` by `[decide.conversions]`; the `\r` escape was added to the spec after the leg wrote this).
  2. Line 244, `.ref(name) =>` became `.ref(n: name) =>` (`[rec.pattern-binding]`: a pattern binds a field by its own name; `name` was the leg's guess at a field called `n`). This one repaired 12 follow-on `A001` findings.
  3. Line 354, `String([Char(codeAt(units, idx))])` became `String([Char(codeAt(units, idx)) ?? '?'])`. New `DIFFERS`: where the original shows a lone surrogate as the found text, the port shows `?` (no corpus case reaches it: a lone surrogate cannot come from the sample texts).
- **calculator: none** to the source. The host that runs it must set budgets the port's shape needs (below).

All three had been "paper" ports: the first time any of them ran, they were right. The red evidence: the PEG port is refused 14 times before its three rewrites; and breaking one sign in the optics port (`eta * cosi - sqrt(k)` to `+`) fails the raw-ray and aimed-ray tests at once (reverted).

## Floating point against V8

`sqrt`, `sign` and the four basic operations are exact in V8 and Bench, so every optics result that does not pass through `sin`, `cos` or `hypot` is compared **bit for bit** (the raw rays, the systems, first-order optics, sag and the code indexes). The aimed rays launch through `sin`/`cos` (an infinite object) or `hypot` (a finite one), where V8's platform math and Bench's fdlibm port may differ; they are compared with a relative tolerance of 1e-12 (against `max(1, |a|, |b|)`): a few ulps of difference in one launch direction (about 1e-15) carried through the 12-step secant search stays far under it, and a wrong formula, sign or missed case is off by 1e-6 or more. **Measured on Apple silicon (Node 26): all 1,824 aimed rays are bit-identical to V8's; the largest relative difference is 0.** On a machine whose V8 fuses multiply-adds in `sin` or `cos` the tolerance is what keeps the test green; `cargo test -p bench-eval --test ports -- --nocapture` prints the count and largest difference. The calculator's `pow` (stock V8 is the platform's `std::pow`) printed identical text on every case; calculator numbers are compared as printed text, so any difference would fail it exactly. No value is past a tight bound, so no per-value cause is recorded.

**Native and wasm bits.** Running wasm inside `cargo test` is impractical here (no runtime in the workspace). Instead `tests/golden/ports-optics-native.json` holds a sha256 of every aimed and raw ray's Bench result as raw bits (3,184 rays); the test fails if native bits change, and a later wasm run of the same program must reproduce that hash. Rewrite it deliberately with `WB_WRITE_GOLDEN=1 cargo test -p bench-eval --test ports`.

## Bugs found

- **`bench-check`: none. `bench-eval`: none.** (Every probe matched; the corpus was chosen to reach every kind of trace result: 259 missed, 15 reflected, 474 blocked, 612 through among the raw rays.)
- **One limit that needs a ruling (not fixed):** `NEST_CAP` (2,500 live expressions and blocks, `crates/bench-eval/src/interp.rs`) trips the `depth` trap before the depth budget is spent. The calculator evaluator's runaway-recursion case (`fn f(x) = f(x)\nf(1)`) should reach the program's own 120-call limit and fail with "function calls nest too deeply"; each call level of the program is about 9 nested `ev` calls and between 29 and 37 live expressions and blocks (3,500 is not enough for 121 levels, 4,500 is), so the cap ends it near level 70 to 85. With the cap raised to 4,500 the case matches the JS answer exactly, in a default 2 MiB test thread, debug build. Raising the cap is an interpreter safety decision (the cap exists so a 1 MiB stack holds the whole budget); I left it at 2,500 and pinned the divergence in `tests/ports.rs` (`calc_results_match` accepts a `depth` trap for that one case and counts it, so a change shows). The README Trap says the same. Related and expected: the port's recursion needs the host's depth budget at about 1,100 (set to 2,400 in the test, default 372) and its `src()` rebuilds `text.units` per node, so a run needs a cell budget of about 4e9 (default 1e7); both are the port's shape (`DIFFERS` already says the host's limits bound it), but they are what a host of this evaluator must configure. A leaner `src` would not need the cells.

## Timings

All on one Apple-silicon laptop; `cargo test -p bench-eval --test ports` (debug) runs the eight fast tests in **0.38 s** (about 3,200 optics rays, 182 PEG cases with `parseInto`, 57 calculator cases). The prerelease test (`-- --include-ignored`, the default 3,000,000-step budget running out on a 2,000,000-character text, matching the JS golden's counts, message and stats) brings the file to **5.2 s** in debug and about 0.3 s in release (`cargo test -p bench-eval --test ports --release`). One call from the CLI: `wb bench run crates/bench-eval/tests/ports/optics.bench sag '[50.0, 10.0]'` prints `1.0102051443364388` in 0.10 s (`time target/debug/wb ...`). Goldens: `node scripts/parity/parity.js bench-ports` writes `ports-optics.json` (1.8 MB), `ports-peg.json` (0.4 MB), `ports-calc.json` (0.3 MB) and `ports-peg-big.json`.

## Findings about the design, from running the ports

- The round-4/5/7 drafts' claim that the ports "check" was honest, and checking was enough: `[decide.conversions]` and `[rec.pattern-binding]` were the only spec points a port tripped.
- A parser-written grammar cannot hold an astral range in a class (`peg-grammar.js` splits the endpoints by UTF-16 unit and reports the range "runs backwards"), so the port's `cls` ranges, held as code points, are never exercised above U+FFFF. Not a port bug; a gap in the original.
- `wb bench run` takes a record as an object, a union case as `{"case": ...}` and a `vec3` as an array, which made every comparison a JSON conversion with no hand-written glue; the `Fails::Of` type is enough to read a `fails <E>` result.

## Not done (close-out, left to the integrator)

Deleting `kit/bench`'s JS parser and tests and `spike/rust/optics`, and correcting `kit/bench`'s README, per the leaf's close-out. Criteria xL2 (1,000 rays), hWr (PEG and calculator) and y9Q (this document) are met by the tests and this file; 3XP is not.
