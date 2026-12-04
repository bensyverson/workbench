# Report: draft A (strict TypeScript), port of Grotesk prims

## 1. Difficulty

**2 of 5.** Most of the module is plain arithmetic, loops and records, and the "valid TypeScript" premise let me write it almost as the original. Four things cost real thought: the `path` builder (a closure-and-mutation object, so it became list-in, list-out functions), the `see` closure in `bounds` (record accumulator), `fromPathData` (a regex and `Number`, both refused, so a hand scanner), and `map` (a function that returns a partial record). The refusals were all clear and each had a natural replacement. What was missing is mostly small syntax the draft never mentions (function types, `+=`, `.length`'s type).

## 2. Per section of the draft

- **Lines and files**: clear. The continuation rule is easy to follow but I stayed away from lines that start with `(` or `[`. No need to import anything.
- **Numbers**: helped most. "`number` is the default" meant I never needed `i32`/`f32`. The `??` plus arithmetic parenthesis rule caught `rec.adv ?? 230 * F.w`. Missing: the type of `.length` (number or i32?), and whether a `for (let i = 0; i < <number>; i++)` loop over a `number` counter is fine (counting form only, but with which type?). `Infinity` is listed, so the sentinel survived; the task text suggested it might not.
- **Strings**: helped: template literals with exact number printing are what `pathData` needs. Missing: `+=` (I used `d = d + ...`), string escapes `"\t"`, and a way to split on several characters or scan characters (I used `for...of`, which worked).
- **Absence**: `adv: number | undefined` and `??` were clear. `null` refusal forced the `open` flag in `fromPathData`; fine.
- **Records**: the refusal of field assignment with the named fix (`{ ...r, f: v }`) was exactly right and I used it. Spread of a record with an overriding field is shown only in the fix text; I assumed it works inside lambdas and in list literals. Missing: how to write a record that is a *partial* update.
- **Lists and maps**: `toReversed`, `with`, `at`, `reduce` with initial, `map` all there. The mutation rule (made here, not yet passed) is mostly understandable but has edge cases (see Guesses). Computed-key refusal on records pointed to `Map`, good.
- **Variables and functions**: "top-level functions declare everything" was clear. Missing: **function types** (no syntax shown for a parameter that is a function, so I could not write a generic `map(contours, f)`), whether a local `const f = (a: number) => ...` may annotate its own parameters, `let x: T` without a value, comma-declarators (`let a = 1, b = 2`; I split them), default-parameter spelling worked as shown.
- **Also refused**: complete; `forEach` refusal in the lists section told me the fix.

## 3. Guesses

1. `const K90 = 0.5523`: top-level non-function `const` with a number literal, no annotation. Without the draft: I would write it exactly so.
2. Counting loop `for (let i = 0; i < pieces; i++)` where `pieces` is a `number` (not an `i32`). Without the draft: same code.
3. `.length` is a `number`, so `nodes[nodes.length - 1]` is a legal index. Without the draft: same code.
4. `off = []` after `off.push(...)`: a fresh list that can be pushed to again. Without the draft: same code.
5. `"\t"`, `"\n"`, `"\r"` escapes in string literals. Without the draft: same.
6. After `out.push(cur)` the list is frozen, and a later `cur = [...]` makes a new mutable one. Without the draft: I would have mutated `cur` after storing it (the original does, for commands after `Z`).
7. Top-level `const GLYPH_NAMES: Map<string, string> = new Map([...])` with entries as `[k, v]` tuples. Without the draft: same.

## 4. Behavior that differs

1. `words`: only space, tab, newline, carriage return separate tokens, where the original `\s+` matched all Unicode spaces. Forced by `split` taking only a string and regexes being refused. Never matters for `pathData` output.
2. `coord`: a missing coordinate is NaN, the original had `undefined`. Forced by records needing a number type and no `undefined` arithmetic. Only reachable on malformed data.
3. `fromPathData` number parsing: `parseNumber(w) ?? NaN` replaces `Number(w)`. `Number("0x10")`, `"Infinity"`, `"1_0"`-like or `"1e"` inputs would read differently. Forced by `Number(<string>)` being refused. Round trip of `pathData` output is unaffected.
4. `L`, `C`, `Z` with no contour open (before any `M`, or after a `Z`) are skipped. The original threw a TypeError (or, after `Z`, appended to the finished contour). Forced by "no exceptions" and frozen lists.

## 5. Rewrites

- `path` builder object to `path`/`lineTo`/`arc`/`done` over a plain list: moderate change. The call chains in `ring` and `band` became nested calls and are harder to read (`band` is one long line). Logic unchanged.
- `done`: no pop plus field assignment; builds `[{...first, type: "CURVE"}, ...slice]`. Small.
- `near`, `signedArea`, `r1`, etc.: arrow consts to function declarations. Trivial.
- `signedArea` and `bounds`: `forEach` to counting loops. Small.
- `poly`: `([x, y]) =>` destructured parameter avoided with a `line` helper. Small.
- `at` closure in `band` to top-level `ellipsePoint` with `cx, cy` parameters. Small.
- `map(contours, f)` to three inlined double maps: small duplication, but it dropped the "partial record" trick.
- `see` closure in `bounds` to `grow` returning a record: small.
- `fromPathData`: regex to `segments` plus `words` scanners, `null` to an `open` flag, `first.type=` to slot replacement: the largest change (about 60 lines for what was 20).
- `GLYPH_NAMES` object to `Map`: small.

## 6. Refusals you expect

- `c[i].type = ...` / `first.type = "CURVE"`: "Records cannot change; write `first = { ...first, type: "CURVE" }` (needs `let`), or replace the list slot." Mine used a slot, which the message should offer.
- `d += ...`, if `+=` is refused: should say "write `d = d + ...`", and say clearly whether `+=` is allowed.
- `const at = (r, q, a) => ...` local lambda with no call site: "cannot infer parameter types; annotate them or make this a top-level function".
- `(p) => ({ x: ..., type: "LINE" })` with no contextual type: "literal `"LINE"` has no tag type here; annotate the result".
- Function-typed parameter (`f: (p: Node) => ...`): "function types are not allowed in signatures", if that is intended, with the fix to inline.
- `x0 === Infinity` is fine, but a checker might warn about `-Infinity` literal; clarify.
- `nodes[nodes.length - 1]` should not fail if `.length` is a number.
- A `let` list reassigned inside a loop after being pushed to: if refused, say which rule (frozen after push?).

## 7. What I would change in the draft

1. **Say whether function types exist and how to write one** (`(<a>: <T>) => <R>`), and say that a function may be a parameter of a top-level function. Without it, `map(contours, f)` cannot be written generically.
2. **Settle the small syntax**: the type of `.length` (number), `+=`/`-=`/`*=` on numbers and strings, string escapes, comma declarators, `let x: <T>` without value, destructuring in lambda parameters and `for...of`, and counting-loop counters of type `number`.
3. **Spell out the list-mutation rule with a loop example in placeholders**: reassigning a `let` list, pushing in a loop, what "stored" means (`out.push(cur)` freezes `cur`), and whether `cur[0] = <record>` counts as a change through the variable.
4. State what `Number`-replacement `parseNumber` does with an empty string and with `Infinity`/`0x` text (so `fromPathData`-style code knows whether to keep NaN).
5. Offer a standard way for a builder: a short "chaining by returning a new list/record" note under Records, since agents will reach for a builder object.
6. Say how a string is scanned or split by several delimiters (a `splitAny` or a documented `for...of` idiom), since regex refusal leaves no obvious route.
7. Say whether a literal like `"LINE"` inside a lambda body gets its type from the lambda's expected result type.

## 8. Counts

- Lines in the port: 345 (comments and blank lines included).
- `GUESS` lines: 7. `DIFFERS` lines: 4. `REWRITE` lines: 13.
