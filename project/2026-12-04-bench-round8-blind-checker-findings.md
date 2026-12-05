# Findings: round 8, blind legs against the real checker

*2026-12-04, leaf `gJ6zjb`. Two fresh agents (Sonnet, Haiku; never Opus) ported Lens Bench's ray tracer ([task 5](../scripts/bench-lang-trial/task-optics.md)) to Bench, given [LANGUAGE.md](../kit/bench/LANGUAGE.md), the task and `check-r8.sh`, and told to iterate until it passed. The checker is the native `wb bench check`, so the messages are what was under test. Process: [dogfooding.md](dogfooding.md). Legs and their reports: `scripts/bench-lang-trial/legs-r8/optics-sonnet/` and `optics-haiku/` (`REPORT.md`, `optics.bench`).*

## The numbers

| Leg | Runs of `check-r8.sh` | Checker findings over the runs | Lines | GUESS / DIFFERS / REWRITE |
|---|---|---|---|---|
| Sonnet | 2 | 1 (an `A007`) | 402 | 5 / 3 / 7 |
| Haiku | 1 that mattered (its second run was a repeat with no edits) | 0 | 312 | 3 / 5 / 8 |

Reproduce: `bash scripts/bench-lang-trial/check-r8.sh scripts/bench-lang-trial/legs-r8/optics-sonnet` (and `optics-haiku`) gives exit 0 on both, with the widened run checks below; `wc -l legs-r8/*/optics.bench`; `grep -c "GUESS:" legs-r8/*/optics.bench` (and `DIFFERS:`, `REWRITE:`). The marks counted by grep are one or two more than Sonnet's own report says (its report: 2 DIFFERS, 6 REWRITE); Haiku's match its report.

Neither file is a copy of round 7's. Both ports cover every function and constant in the three JavaScript files. Criterion 06X (both legs' files pass) holds.

## Sonnet

**Runs.** Run 1: `A007 Expected 'f64', found '[ParaxialRun]'.` at the `efl: inf` field value in `firstOrder`. Run 2, after renaming the local to `atInf`: clean, every run check passing. Five `GUESS` comments were added afterwards (comments only).

**The diagnostic that cost a run.** The leg had named a list of runs `inf`. `[call.local-shadows]` lets a local take a constant's name, so inside its scope `inf` meant the list, and `efl: inf` was a type mismatch with no word about the shadowing. The leg did not call the message misleading; it lost one run and wrote down what it wanted: a tip naming the local and `core.inf`.

**Fix, made.** `A007` now carries a tip when the mismatched expression is a bare name that is a local shadowing a core function or constant: "`inf` is a local declared at line 4, which shadows the core's `inf`; write `core.inf` for the core's, or rename the local." (`crates/bench-check/src/cx.rs`, `shadow_tip`; tests `shadow_tip_*` in `crates/bench-check/tests/names.rs`: red first, all three failing before the change, plus one that a plain local gets no such tip.) `core.<name>` is how LANGUAGE.md spells the qualified core name (`[lines.core-prelude]`). The tip gives the line, not a span: a diagnostic has one range, and the tip is text. Reproduce: `cargo run -q -p wb-cli -- bench check <a file with record R { efl: f64 } and let inf = <a [int]> then R(efl: inf)>` prints it; `cargo test -p bench-check --test names shadow_tip`.

**What the tip does not cover.** It fires only where the mismatched expression is itself the bare name (a field value, a `return`, an argument, a `let` initializer). `inf * 2` with `inf` a list is an `A036` (`*` does not take `[int]` and `f64`), and that gets no tip. Nothing in the trial needed it; if a later leg shadows a name inside a larger expression, extend `shadow_tip` to the operand spans.

**Guesses (all accepted).** A statement `match` arm block may assign outer `var`s (the spec says only lambdas cannot); `return` in a match arm in a `for` returns from the function; `let t: f64` assigned in both branches after an early return; `?? -1` without parentheses; a record field value that is an `if` expression; `List(3, (w) => ...)`; a `vec3` indexed by an `int` variable; `max(0, r*r - y*y)` read as the function and not the `[T max n]` keyword; integer literals as record arguments taking `f64` from the field. None was refused, so LANGUAGE.md is consistent with the checker on each; the unwritten ones (the `match` arm assigning outer `var`s, `return` inside an arm) are worth one line each in LANGUAGE.md.

**What it reached for first.** `Infinity` to `inf`, `Number(cell)` to a helper, `forEach((s, i) => ...)` to `.indexed()`, destructuring to separate `var`s; it nearly wrote Swift's `if let`. LANGUAGE.md's JavaScript table covered the rest.

**Wanted, not given.** `ray.pos.x += ...` on a vec field (`[decide.vectors]` mentions `<v>.<x> = ...`; whether compound assignment works on a field of a record's vec is untested here), and a shorthand for three fields as a `vec3`. Both are one leg's wish: evidence of friction, not a design.

**Massage.** None. Its file went from the leg to this review unedited.

## Haiku

**Runs.** The first run was clean: no findings, all 12 run checks passing. The second was a repeat to confirm the exit status.

**Diagnostics that misled.** None; no finding was raised.

**Guesses (all accepted).** `let t: f64` assigned in `if`/`else` branches that also `return` on some paths; a `match` expression with a `_ => none` arm taking its declared return type `Ray?`; `1e6` as an `f64`; narrowing `text == none` on a `String?` parameter then `text.trim()`; `upTo: int = -1` as a default; `[0, 1, 2].map((w) => run(...))` inferring `int`.

**Shape choices that differ from Sonnet's** (the task leaves them open, and they made the verification below need an adapter): rays as records of six floats (to keep the JavaScript's order of operations literal) where Sonnet used `vec3`; a record `FieldPoint { dist, theta = 0, height = 0 }` with `dist == 0` as the test, as the original, where Sonnet made it a union (and marks the `dist: 0` finite case DIFFERS); points as tuples `(f64, f64)` where Sonnet used `vec2`; the stop-hit helper returning `Ray?`.

**Massage.** None.

## What neither run check could see, and the widening

Both legs said so: `check-r8-run.mjs` called only `sag`, `indices`, `codeIndex` and `geometryProblems`, so `traceRay`, `aimedRay`, `firstOrder`, `atPlane` and `parseCatalog` were checker-clean but unverified. It now also calls:

- `firstOrder`, on 12 of the 32 golden cases (three of each lens, spread);
- `traceRay`, on about 60 of the 1,360 golden raw rays (the first three of each result kind, then evenly spread);
- `aimedRay`, on about 60 of the 1,824 golden aimed rays (the same sampling, including the `none` results);
- `atPlane`, on three golden through rays.

The expected values are the ports' goldens, `crates/bench-eval/tests/golden/ports-optics.json`, which `scripts/parity/bench-ports.js` writes from the JavaScript originals (`paraxial.js`, `trace.js`, the lens files, a seeded random corpus). The systems come from the golden too, so the tracer is tested independent of the leg's own `buildSystem`. Tolerance 1e-12, relative above 1, as `crates/bench-eval/tests/ports.rs` holds the aimed rays; the JavaScript originals are not matched bit for bit.

The legs' tracer types are their own, so the script carries one adapter per shape (`SHAPES.flat` for Haiku's, `SHAPES.vec` for Sonnet's), chosen by the union's name, and fails with a message when a file has neither. That is a cost of leaving types free: a third leg with a third shape needs a third adapter. `parseCatalog` and `buildSystem` are still not called (their JSON shapes differ too, and `geometryProblems` already covers part of `buildSystem`'s logic); `buildSystem` against the golden's `lenses` entries is the next widening.

**Result.** Both legs pass all of it. `node scripts/bench-lang-trial/check-r8-run.mjs target/release/wb scripts/bench-lang-trial/legs-r8/optics-sonnet/optics.bench` (and `optics-haiku`): "run checks: all passed", exit 0, 164 lines each, 0.4 s. Neither tracer is wrong. To check the check bites: a copy of Haiku's file with `-sin(cfg.theta)` changed to `sin(cfg.theta)`, and `1.000001` to `1.00001`, fails 33 of the checks (scratch copy, not kept).

So the trial's claim stands more strongly than the report's: two blind ports of a 3-D ray tracer with a secant aiming loop, written from the language document and the checker alone, agree with the original to 1e-12 on every sampled ray, with no checker finding after the first on one leg.

## The `toF64` gap

**The behavior both legs wanted:** read a catalog cell as JavaScript's `Number(text)` does. Both wrote the same helper (`numberOf`: missing cell is `nan`, `trim`, `""` gives 0, else `toF64() ?? nan`), and both marked the residue DIFFERS: `Number` accepts hex (`"0x1f"`), `"Infinity"`, `.5`, `1.`, and `toF64` refuses them, while `toF64` accepts `inf` and `nan` (which `Number` reads as NaN).

**What LANGUAGE.md says.** `[num.parse]`: `toF64` reads back everything a float prints as, including `inf`, `-inf`, `nan`; it does not trim, `""` and `" 1"` give `none`, and a port of `Number` marks DIFFERS. `[decide.conversions]`: an optional sign, decimal digits with an optional fraction (`.5` and `1.` refused) and exponent, or `inf` or `nan`; no whitespace, hex or empty string. The JavaScript table (line 309) lists `Number(s)` as `<s>.trim().toF64()`, "an optional". So the legs followed the document: they found the `trim` and `""` differences it names, and wrote their own helper for the `""` case the table row does not give a recipe for.

**Options.**

1. **A documentation fix only.** The table row for `Number(s)` says what the helper is: trim, then `""` as 0 where the source's `Number` does, a `none` as NaN where it must, and DIFFERS for hex, `Infinity`, `.5`, `1.`. No new API; every program keeps its meaning. A blind agent finds it as the obvious thing, because both did and both agreed. It leaves each port writing five lines.
2. **A new core function** with JavaScript's `Number` rules (`<s>.toNumber()`). Ports of JavaScript get the exact form, no helper, no DIFFERS. It enlarges the core by a function whose rules (hex, `Infinity`, whitespace, `""` as 0, `0b`, `0o`, numeric separators absent) are JavaScript's accidents and would then be fixed in the language; a later backend must lower them. It also gives two parse functions with near-identical names, against the smaller-surface preference.
3. **Change `toF64` to trim, or to accept `.5` and `1.`.** Small and closes most of the practical gap. It changes what a legal program does (a `none` becomes a number), breaks the stated round trip with no whitespace, and is a language change, not a doc change.
4. **A package, not the core:** `numberOf`-style helpers in a Bench package a workbench `use`s. Keeps the core small and the DIFFERS visible; costs a package and a decision about where it lives. The no-escape-hatch rule is met (it is Bench).
5. **A named option on `toF64`** (`<s>.toF64(trim: true)`). Covers the legs' helper exactly, but couples one function to a ported language's quirks, and the options would grow.

**Recommendation.** Option 1 now, and no core change. Reasons: both legs reached the same helper from the document, the residue (hex, `Infinity`) does not occur in a catalog of decimal numbers, and a DIFFERS marker is the honest record of a gap in a port. Spend one line of the table row on `""` giving 0 where the source's `Number` does. If a third port needs the same helper, option 4 (a shared package) is the next step, before option 2.

> **Made (main thread, session 48):** option 1. The `Number(s)` row of LANGUAGE.md's JavaScript table now gives the helper with placeholders and names the `none` cases to mark DIFFERS; the snippet checks and runs under `wb bench check` and `wb bench run`.

**A taste question for Ben** (not decided here): `.5` and `1.` are refused by `toF64` by ruling. Hand-written decimal data often has them, so a data-reading workbench will meet it more often than hex. The ruling's reason is not recorded where this review looked (`[decide.conversions]` states the rule, not why); whether to accept them is a language decision.

## The shadowing question

Should a local that shadows a core name be refused, or warned about, at its declaration? LANGUAGE.md already answers the refusal: `[call.local-shadows]` says a parameter or local may take a library function's or constant's name (`tan`, `count`, `inf`), and `[decide.shadowing]` allows an inner block to shadow an outer local. So no rule was added. What is open is only whether a *warning* at the declaration belongs in the checker's coming warnings leaf (`iqP7bZ`): a warning on every local named `count` or `min` would be noisy (both are common), and Sonnet's cost was one run. The tip at the mismatch does the work where it matters. Recommendation: no declaration warning; leave to that leaf if it wants a quiet category.

## Decisions made without the user

- **The shadowing tip, not a rule.** Passed over: refusing the shadowing (contradicts `[call.local-shadows]`), warning at the declaration (above).
- **Goldens through the ports' file, with samples**, not the original JavaScript tracer called live (what `check-r8-run.mjs` does for the small functions). Live would need the leg's system built from the leg's own `buildSystem`, whose shape differs per leg; the golden's systems are the same for both. Passed over: the full 3,000-ray corpus (about 5 minutes per leg with a process per call; the sample takes 0.4 s).
- **One adapter per leg shape**, keyed on the union's name. Passed over: a generic reader of the leg's declared types (more machinery than two legs justify).
- **`toF64`: recommend, not build.** As briefed.

## What changed

- `crates/bench-check/src/cx.rs`, `crates/bench-check/tests/names.rs`, `crates/bench-check/README.md` (the `A007` row): the shadowing tip.
- `scripts/bench-lang-trial/check-r8-run.mjs`, `check-r8.sh` (header), `README.md` (round 8 line): the widened run checks.
- This document.

Gate: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `npm test`, `npm run typecheck`; results in the leaf's report.
