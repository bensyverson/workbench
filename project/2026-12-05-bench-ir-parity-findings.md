# bench-ir parity findings

*2026-12-05, par51, leaf 2Dcv8Q.* bench-eval (the tree walker, the spec's executable form) and bench-ir's IR interpreter, compared on everything: the value (each float to the bit), the failure, the trap (kind, file, span, function) and the step, depth and cell counts. Two differences were found. Both were bench-ir's, and both are fixed, each with a regression test in `crates/bench-ir/tests/parity_findings.rs`. LANGUAGE.md says nothing on either, so bench-eval wins (for the first, the IR design's trap-span rule agrees). Each one gets a proposed `[decide.*]` entry below. Neither proposal has been written into the spec.

> **Ruled (main thread, session 51):** both entries are in LANGUAGE.md as written below.

## What runs through both engines

| Suite | What | Figure (reproduce with) |
|---|---|---|
| `tests/interp_corpus.rs` | every program in bench-eval's tests: each `rt!` case, plus every other string literal that reads as a program (the `budgets.rs`-style probes, run under `LITERAL_BUDGET`), first at full budget, then with each budget cut to one short of what the run used | 265 programs compared, 613 cut runs trapped; 10 not lowered, all stage 2 number ranges (`cargo test -p bench-ir --test interp_corpus -- --nocapture`) |
| `tests/parity_ports.rs` | bench-eval's port tests, now written once over an engine (`crates/bench-eval/tests/ports_common/`), run on an engine that calls both and fails on any difference | optics: 1,000 raw and 1,000 aimed rays, bit for bit; PEG trees, failures and counts; all 57 calculator cases; the 2,000,000-character PEG run is prerelease (`cargo test -p bench-ir --test parity_ports`, `-- --ignored` for the big one) |
| `tests/parity_gen.rs` | seeded random programs, at a small budget and then with each budget cut to one short | 200 seeds in the fast suite; 5,000 seeds prerelease, with no difference: 1,314 ran to a value, the rest trapped (index 1,026, overflow 858, depth 559, division-by-zero 471, conversion 415, steps 158, negative-exponent 110, cells 89). With the cut runs, that is 5,559 depth traps, 5,158 steps and 4,185 cells (`cargo test -p bench-ir --test parity_gen a_long -- --ignored --nocapture`, 30 s) |

`run_common::agree` is now exact. Before, it let one span difference through, capped at 3 at full budget and 5 at cut budgets. It also compares the value's debug form, because `show` prints `-0` as `0`.

## Difference 1: a trap in a place's walk was reported at the whole statement

**Seen:** six corpus programs, one at full budget and five with the cells budget cut. When `xs[5] = 3` traps `index`, or a store adds a map key and runs out of `cells`, the IR reported the whole assignment's span (`xs[5] = 3`). bench-eval reported the place's span (`xs[5]`).

**Cause:** an IR `Place` held no span, so the interpreter fell back to the statement's span.

**Settled by:** LANGUAGE.md does not say where a trap is reported, so bench-eval wins. The IR design agrees with bench-eval ("What a trap's span is": an index trap is at the index; a cells trap is at the expression that made the value). That is a design rule, not a spec rule, so the proposal below promotes it into the spec.

**Fix:** `Place` now has `span: Option<SrcSpan>` (set with `Place::at`). Lowering sets it to the place as written, the way bench-eval's `resolve_place` does: an index or member takes its own span, and a parenthesis passes the inner span through. The defaults stored for a place (`flush_inserts`) carry the span of the whole place, because bench-eval adds those keys while it walks the whole place. The interpreter reports the walk's traps at the place's span; inside a core body, the call that entered the body still takes precedence. The verifier checks a place's span (V603). Code: `src/ir.rs`, `src/lower/place.rs`, `src/interp/place.rs`, `src/verify/expr.rs`. Tests: `a_store_through_a_place_traps_at_the_places_span` and `verify_negatives::a_bad_span_on_a_place_is_found_at_the_statement_that_holds_it`.

**Proposed entry:** **[decide.trap-span]**: "A trap is reported at the expression that stopped. For a place's walk (an index out of range, a cell for a map key the place adds), that is the place as written (`<xs>[<i>]`, `<m>[<k>, default: <d>]`), not the whole statement. Inside a core function, it is the call of that function."

## Difference 2: a compound assignment to a missing map entry added the key before its arithmetic

**Seen:** the random sweep, seeds 2, 65 and 106 out of the first 200. In `m[2, default: 2147483647] += deep(2)`, the `+` overflows. bench-eval counted no cell for key 2; the IR counted one.

**Cause:** bench-eval runs a compound store as: the place, then the value, then a read of the old value, then the arithmetic, then the store. The read of a missing entry returns the default without inserting it (`Op::Get`), and only the store adds the key and charges the cell. Lowering stored the default first (`flush_inserts`) and then read it back. So the key was added, and charged, before the arithmetic could trap. A successful run counts the same either way. Only the cell count of a trapped run shows the difference.

**Settled by:** `[decide.assign-order]` puts the store last, and `[decide.budgets]` charges a cell for "storing a new map key". bench-eval's order is the plain reading of both. `[map.default]` ("set to `<v>` first if the key is missing") could be read either way, so this is a proposed entry rather than a ruling.

**Fix:** for a compound store whose last step is an entry with a default (`split_own_entry`), lowering now reads the old value as `select(miss, unwrap(d), read m[k])` and leaves the plain store to add the key. Defaults on the parent maps are still stored before the read, as bench-eval's read adds them. A push or an `inout` argument through such a place is unchanged: bench-eval's `Op::Take` adds the key first, and so does the IR. Code: `src/lower/stmt.rs` (`assign`), `src/lower/place.rs`. The constructs golden changed by that one statement. `lower.rs::a_map_place_default_with_a_failing_call_runs_in_an_if` now checks that the default is read once it is known, where it used to check that it was stored. Test: `a_compound_store_to_a_missing_entry_adds_the_key_after_the_arithmetic`.

**Proposed entry:** **[decide.map-default-compound]**: "In `<m>[<k>, default: <d>] <op>= <v>`, a missing key's default is the old value, and the key is added by the store, after the arithmetic. If the arithmetic traps, no key was added and no cell is charged. A changing call (`push`) or an `inout` argument through the place adds the key before the call."

## The generator's shape, and why

Three options were weighed:

1. **Type-directed generation of Bench source** (chosen).
2. Mutating the corpus programs.
3. Generating IR directly.

Option 3 skips the parser, the checker and lowering. Those are half of what parity has to cover, so it was out. Option 2 has a low check rate, and it can only reach forms the corpus already holds. Option 1 builds every expression for a type it must have, from typed variables in scope, literals, operators, calls and core functions, so a program checks by construction. The sweep asserts that it checks: a failure there is a generator bug. Generating text means each program goes through the whole pipeline the engines share, and a failing seed prints a program someone can read and cut down. SplitMix64 makes the seeds give the same programs on every machine.

Bench has no undefined behavior, so every generated program is defined, traps included. The generator's job is to keep traps rare enough that the code after them still runs. A form that can trap (a raw index, an `int` `*`, `int(<f64>)`, `u8(<int>)`, `**` with an exponent that may be negative, a raw `%`, `removeFirst`) is chosen less often than a guarded twin (`get(..) ?? 0`, a divisor `| 1`, a wrapping or saturating operator). Each budget runs out by design: a `for` of 100,000 passes (steps), `deep(400)` past the default depth of 372, and a list grown 5,000 times (cells). The cut sweep then makes every program that counts something run out of each budget it counts.

**What it covers:** `int`, `u8`, `f64`, `bool`, `String`, `[int]`, `[int: int]`, `int?`, a record and an enum. Arithmetic (checked, wrapping, saturating and bitwise), `**`, conversions, math functions, interpolation including `:.2`, string functions, list functions with lambdas (`map`, `filter`, `reduce`, `List`, `sorted`), map reads with `default:`, `??`, `if` and `match` expressions, a failing function taken apart with `match`, helper calls, and recursion. Statements: `let` and `var`, plain and compound stores through variables, fields, list items and map entries, `push`, `swapAt`, `truncate`, `removeFirst` and `removeLast`, `inout` through every place kind, `if`, `for`, `for in`, `while`, `break` and `continue`, statement `match`, and `if <opt> != none`.

**Not yet:** `try` inside a failing function, unions with payloads, tuples, sets, `Bytes`, `Char`, vectors, `f32`, `?.`, constants, field defaults, function values passed by name, and string `default:` keys. Each one is a new arm in `progen` when someone wants it.

## Generator extension (ir51b, session 51)

progen now also makes `Char`, `f32`, tuples, `Set<int>`, `Bytes`, `vec3`, a union with payloads, nested maps, field defaults, top-level constants, function values passed by name (`apply(twice, x)`, `.map(twice)`), `?.` through `first`, `try` in failing helpers (`tryer`, an `inout` `walk`), and `inout` through nested-map places with two defaults. 200 seeds in the fast suite run in about 0.5 s (`cargo test -p bench-ir --test parity_gen a_short`); the 5,000-seed prerelease sweep agrees (`-- a_long --ignored`).

### Difference 3: a format's cells guard was reported at the whole `{...}` piece

**Seen:** the generator, seed 5 (`"<{f64(g * g):.2}>"` with the cells budget cut). bench-eval's `print` guards the decimals at the interpolated expression; the IR's `format` primitive was at the piece. **Fix:** lowering sets the span of `format` to the expression's. LANGUAGE.md is silent; bench-eval wins. Test: `parity_findings::a_format_guard_traps_at_the_expression`.

### Differences 4 and 5 (vYsBiJ, rev51b-ir): `inout` place defaults and the keys one walk adds

Ruled for bench-eval (LANGUAGE.md). An `inout` place's map defaults are stored when that argument runs; a walk's new keys are charged together (`prepay`). Tests: `review51b_probes.rs`.

### Derived fields (7mVr6y)

Not a difference the sweep found: lowering stored `none` (the verifier refused it). Fixed as described in the bench-ir README ("Derived fields"). `out` is allowed on the state record only, so the sweep, whose programs have no builder or language, cannot reach it; `tests/derived_fields.rs` does.

## Changes beside the fixes

- **bench-eval's port tests are engine-generic.** They moved, unchanged, into `crates/bench-eval/tests/ports_common/`. Each now takes an `Exec`, and `tests/ports.rs` runs them on bench-eval. The calculator test no longer wraps its run in `run_on_stack`, since an `Engine` call owns its stack.
- **bench-ir builds at `opt-level = 3` in the dev profile** (root `Cargo.toml`), as bench-eval and bench-rt already do. Unoptimized, the calculator's runaway-recursion case (926,698 steps) took 3.8 s in the IR alone. With the change, the workspace's Rust test run takes 25.2 s after a build (`time cargo test --workspace -q`).

> **Correction (main thread, session 51, from rev51b-ir's review):** the "Not yet" list above is incomplete. progen also has no lambdas or higher-order core calls, generics, nested maps, parenthesized places, `inout` on a nested place, or closures of any kind, so the sweep does not exercise closure-union sharing or nested defaults. The review found two differences there (vYsBiJ): an `inout` place's default stored after later arguments, and a place's added keys charged one by one.
