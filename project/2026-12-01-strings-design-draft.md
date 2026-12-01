# Draft: reading text, and building a parser's data, in the CPU tier

*2026-12-01, leaf `ERDqAV`. A design draft; nothing here is built. It answers Ben's ruling of 2026-12-01 (strings should be expressible, even if only in the CPU tier; read-only strings in Bench are optional) and its scope addition (what a Packrat/PEG parser and its AST need beyond strings). Inputs: [the CPU tier draft](2026-11-27-cpu-tier-draft.md), [the rungs 2, 3 and 6 findings](2026-12-01-rungs-2-3-6-findings.md), [the sketch findings](2026-11-27-sketch-feasibility-findings.md), the READMEs and files cited inline. "VERIFIED" marks a file:line or a probe; "UNVERIFIED" marks a claim from a README or from inference that no run or read here confirmed. Probes: two scripts in the session scratchpad, `ERDqAV-probe.mjs` and `ERDqAV-probe2.mjs` (they call `lowerLayout` of [kit/define/test/page-layout.js](../kit/define/test/page-layout.js), the CPU-tier test Dialect, with `switches.verify` on, which is what `npm test` does: [kit/lower/README.md:39](../kit/lower/README.md)). They are not checked in; if the design is accepted, the probes of section 11 become `scripts/feasibility/` files.*

## 1. Goal, and the minimal first stage

**Goal.** A language-design workbench (the playground), a text layout (Grotesk, Book) and any parser need to read a string's characters and build trees and tables from them without leaving the checked language. Today they cannot: `s.length` and `s.charCodeAt` are L002, `s[i]` is L009 ([kit/docs/lambdas.md:28-38](../kit/docs/lambdas.md), VERIFIED by reading), and both playground legs put the whole parser in trusted runtime JS ([rungs findings](2026-12-01-rungs-2-3-6-findings.md), "What the playground rung settled").

**The proposal under evaluation** (Ben's brief): a bounded immutable string `str<N>` like `list<T,N>`, with length, code at index, slice, indexOf and `===`; concat only into a bounded string; GLSL refuses it.

**Verdict, in one paragraph.** The proposal is sound for what it bounds and wrong as a *first* stage. A bound buys two things: a static cost for every operation, and Bench-legal reads (a loop `i < s.length` needs a max). Neither is what the parser needs first. It also collides with a type the IR already has: `str` is unbounded and Bench already concatenates and compares it (section 2), so `concat only into a bounded string` would refuse code that lowers today, and two string types would sit side by side. **Recommended first stage (A): no new type.** Two operations on the existing `str`, both CPU-tier: `s.utf16Codes()` (the string's UTF-16 code units as a read-only list of numbers) and `fromUtf16Codes(xs, from, to)` (the inverse), with `===`, `<` and `+` as they are. Every read after the copy is list code that the tier already runs (the playground harness ran a scanner over a list of character codes end to end: [scripts/playground-trial/README.md:52](../scripts/playground-trial/README.md)). **Stage B (optional, Bench, Ben's `str<N>`):** a bounded type at declared boundaries only, which makes `codes` return a bounded list and so legal in Bench. It is specified in section 3 so the first stage does not paint it out.

**What stage A needs beyond strings** (the scope addition), all checked by probe in section 8: growable lists of records, an arena for the AST (section 9) and a memo table (section 10). The parser's first stage is then **A + arena + list memo**; no map type, no recursive type.

## 2. Facts about the code today

| Fact | Where |
|---|---|
| `str` is a named, unbounded IR type; an enum is assignable to it | [kit/ir/verify-rules.js:24](../kit/ir/verify-rules.js), [kit/ir/types.js:97](../kit/ir/types.js) |
| `concat` takes a string and a string or number, gives `str`, any length | verify-rules.js:193-197; lowering: [kit/lower/expr.js:543-546](../kit/lower/expr.js); interp `a + b`: [kit/interp/values.js:110](../kit/interp/values.js); JS `+`: [kit/emit/js/emit.js:29](../kit/emit/js/emit.js) |
| `<`, `<=`, `>`, `>=` compare two strings; `===`/`!==` compare strings by value | verify-rules.js:208, 217; JS emitted as `<` and `===`: emit.js:31 |
| A list type is `{ list, max, len?, grow?, mut?, with? }`; a growable one has `max: GROWABLE_MAX` (10,000,000); read-only unless `mut` | [kit/ir/types.js:9-12](../kit/ir/types.js), verify-rules.js:52-59 |
| A growable list crossing into a declared `max` goes through a `cap` node that traps `capacity` | interp [eval.js:102-106](../kit/interp/eval.js), emit.js:241, [kit/lower/README.md:38](../kit/lower/README.md) |
| A CPU Kernel counts steps (loop passes and calls), depth (default 372) and cells (list items made); a trap is N015 | [kit/interp/README.md:23, 36](../kit/interp/README.md), [kit/emit/js/README.md:25](../kit/emit/js/README.md), CPU draft:110 |
| The draft already specified text: a `text` need, UTF-16 code units, `charCodeAt` NaN past the end, one cell per code unit created, stage 2 "Text, with the PEG parser as its test" | [cpu draft:30, 60, 106, 501](2026-11-27-cpu-tier-draft.md) |
| The tier built three of the five needs (`loop`, `recursion`, `heap`); `text` and `fnref` are not built | [kit/lower/README.md:38](../kit/lower/README.md) |
| A slot says `tier: "cpu"`; on a space a `glsl` target accepts it is D035 | [kit/define/README.md:28](../kit/define/README.md) |
| The LIR refuses a list or a string with no form (R002), a statement or expression it cannot spell | [kit/lir/lower-expr.js:77](../kit/lir/lower-expr.js), [kit/lir/state.js:97](../kit/lir/state.js), [kit/lir/lower.js:206-210](../kit/lir/lower.js) |
| State may hold `"str"` with no bound; `checkState` has a `max` rule for lists only; state is checked and hashed after every step | [kit/define/README.md:24](../kit/define/README.md), [kit/run/README.md:129](../kit/run/README.md), [kit/build/key.js:14-28](../kit/build/key.js) |
| A text Control counts its `max` in **code points**, not code units | [kit/run/control-input.js:30-37](../kit/run/control-input.js) |
| A data file is decoded as UTF-8, fatal, **BOM kept** (`ignoreBOM: true`); `text` and `csv` arrive as strings (csv not parsed), `json` as the parsed value, deeply frozen, in `init` and `step` | [kit/package/content.js:17](../kit/package/content.js), [kit/run/README.md:105](../kit/run/README.md) |
| `str` crosses a seam as a scalar, only into an untagged port; a seam list is `list<T, max>` | [kit/seam/README.md](../kit/seam/README.md), "Seam types" |

**Conflict with a ruling on file.** The job `wCaxl0` carries Ben's note of 2026-11-29: CPU tier stages 2 to 4 stay on hold until a workbench needs them. Ben's 2026-12-01 ruling is that need, so stage 2 (text) is un-parked by it. The leaf note should say so; stages 3 and 4 stay parked. (VERIFIED: `job show wCaxl0`.)

## 3. The type and its operations

### 3.1 Stage A: operations on `str`

| Written | Lowers to (IR) | Result type | Tier |
|---|---|---|---|
| `s.utf16Codes()` | `op: codes`, one operand | read-only growable list of the Dialect's number type, `growable(numberType, true)` (types.js:12) | CPU: records the `text` need |
| `fromUtf16Codes(xs, a, b)` | `op: fromcodes`, three operands | `str` | CPU: records `text` |
| `s === t`, `s < t`, `s + t`, a literal | unchanged | unchanged | both |

- **Why the item type is the Dialect's number type, not f64.** A code unit is at most 65,535, exact in f32 (exact to 2^24: `holdsLength`, types.js:325), and f32 and f64 never mix ([kit/lower/README.md:40](../kit/lower/README.md)): an f32 Dialect that got f64 codes would need `f32(c)` on every read. Same rule as `xs.length` ([kit/lower/README.md:30](../kit/lower/README.md)).
- **`fromUtf16Codes(xs, a, b)`** takes any list of numbers (a growable or a bounded one), a start and an end. It builds the string of `xs[a..b)`; each item is taken as JavaScript's `String.fromCharCode` takes it (to an unsigned 16-bit integer: NaN is 0, 0x1F600 is U+F600). `b` is optional (to the end). `a` or `b` outside `0 <= a <= b <= xs.length` traps `index` (the item store's trap, CPU draft:57). Silent wrapping of a code is a footgun; the alternative, a trap `argument`, adds a trap kind: open question 4.
- **Spelling is open question 3.** `s.utf16Codes()` is a member of `str` (as `xs.length` is a member of every list: kit/lower/README.md:30) and costs no global; `fromUtf16Codes` is the one new free name the kit would own. A Dialect names no vocabulary for either, so neither is a Dialect's choice; that is consistent with `length` and the loop rules being the language's.
- **What `s.utf16Codes()` costs.** A copy: one cell per code unit (CPU draft:106), counted by the interpreter and by emitted JS. After it, every read is a list read with the loop narrowing already built (`for (let i = 0; i < xs.length; i++) xs[i]` is not empty on a read-only growable list the body does not shorten: [kit/lower/README.md:31, 38](../kit/lower/README.md)). A read past the end stays possibly empty and needs `?? 0` (the playground build met this: README.md:52); that is the tier's open question 2 (wCaxl0), not a text rule.
- **Not in stage A:** `s.length` (O(1), no copy; add it if the dogfood asks: question 5), `slice`, `indexOf`, `startsWith`, `String(x)`, `join`, case folding, `normalize`, `localeCompare` (section 4).

### 3.2 Stage B: `str<N>`, the bounded type (optional)

- **IR.** `{ str: N }`, N a whole number from 0 to `STR_MAX` (proposal: `GROWABLE_MAX`, 10,000,000); the named `"str"` stays "any length". `typeProblem` (verify-rules.js:35) gains a branch: N a safe integer, not above `STR_MAX`. `showType` prints `str<N>` (types.js:46). The bound counts **UTF-16 code units**.
- **Declared** at the same places a list's max is: a Dialect's state, slot params and results, object members, ports (`str(N)` beside `list(of, max)`; define README:24), and in a seam as `str<N>` beside `list<T, max>`. Never on a local (CPU draft:56, "capacity lives at boundaries, not on locals").
- **Assignable.** `str<a>` to `str<b>` when a <= b; `str<N>` to `str` always; `str` to `str<N>` never, except through a `cap` node at a boundary (`cap` today takes `e.t.max` of a list: interp eval.js:102; a string branch is one length check). A literal has the type `str<its length>`. Two bounded strings join as `str<max>`: unlike a mutable list (kit/lower/README.md:34: lists join only when identical), a string is immutable, so widening cannot be observed.
- **`+`** gives `str<a + b>` for two bounded strings (as a list concat gives the sum of maxes: kit/lower/README.md:36), L003 when the sum passes `STR_MAX`. **This is not concat-only-into-bounded.** A `+` with a plain `str` operand stays `str`, as it is today, so no existing Program is refused. A local that grows in a loop (`s = s + c`) has no fixed bound, so it is plain `str`; the bound is enforced where the value leaves for a declared type.
- **Past the bound.** Static: a literal or a `+` whose sum exceeds the target is L003 naming both bounds, tip "slice it or raise the bound". Dynamic, in the CPU tier: `cap` traps `capacity` (N015, CPU draft:110, naming the boundary and the max). In Bench, which has no traps (draft:19), a bounded value comes only from a literal, a bounded `+`, a bounded `fromUtf16Codes`, or the host: a host value past N is the host's error (state: N002 like a list past its max, define README:24; slot params: whether kit/run checks a slot argument against a declared max is UNVERIFIED).
- **What it unlocks.** `s.utf16Codes()` on `str<N>` is `list<number, N>`, read-only, with **no `text` need** (its length is bounded, so a counted loop over it is bounded); `fromUtf16Codes(xs: list<_, M>)` is `str<M>`. So Bench gets read-only strings with the same two operations. Any other Bench read stays refused.
- **The Bench-versus-CPU rule, stated once.** A read of plain `str` is the `text` need (CPU only); a read of `str<N>` is none.

## 4. Units, order, equality, determinism

- **Code units, not code points.** Chosen because (1) the draft chose it (CPU draft:60) and JavaScript's `length`, `charCodeAt`, `<` and `slice` are all in code units, so emitted JS and the interpreter agree for free; (2) `stateHash` already walks `charCodeAt` ([kit/build/key.js](../kit/build/key.js), end of file, line numbers approximate); (3) a code-point API needs an iterator that decodes surrogate pairs, which is more language. The cost is real: a character outside the Basic Multilingual Plane is two items in `utf16Codes()`, and a PEG's "any character" can split a pair. A grammar over ASCII or BMP text is unaffected. A lone surrogate is a legal value (a string is a sequence of units); `fromUtf16Codes` can make one.
- **Mismatch to fix or document:** a text Control's `max` counts code points (control-input.js:30-37), so a Control of `max: M` can hold up to 2M code units. A `str<N>` fed by a Control needs `N >= 2M`, or the Control should count units. Open question 6. (A BMP-only text is equal in both.)
- **Equality** `===`/`!==` is by value, code unit for code unit (JavaScript's), exact. No normalization: `"é"` precomposed and decomposed differ.
- **Ordering** `<` is lexicographic by code unit (ECMAScript's IsLessThan). It is **not** code-point order: a character above U+FFFF (two units, high surrogate first) sorts before U+E000 to U+FFFF. VERIFIED by probe: `"😀" < "￿"` is true. Fine for sorted symbol tables (any total order serves them); wrong for a user-visible collation, which is out of scope.
- **Cross-browser determinism.** Guaranteed because ECMA-262 defines them with no locale or Unicode table: length, code unit read, `fromCharCode`, `+`, `===`, `<`, `slice` and `indexOf` if added later. Number-to-text in `+` (`"x" + 0.1`) is defined exactly by ECMA-262's Number::toString (CPU draft:115 relies on it); not probed across engines here (UNVERIFIED). **Not guaranteed and not offered:** `toLowerCase`/`toUpperCase`, `normalize`, `localeCompare`, `\p{…}` regular expressions, `isWellFormed` (availability), anything that reads an engine's Unicode version (CPU draft:48). A workbench that needs case folding ships the table as a data file.
- **JSON canonical form.** `canonical` writes a string with `JSON.stringify` (key.js:23), which escapes lone surrogates since ES2019: VERIFIED by probe (`JSON.stringify("a\ud800b")` is `"a\ud800b"` with the escape). So hashing and the content key are safe for any code unit sequence. A lone surrogate cannot be written to UTF-8 faithfully (`TextEncoder` replaces it with U+FFFD): an exporter must not assume a round trip. UNVERIFIED which exporters exist.

## 5. Seams, state, data files, views

- **A seam** carries `str` as a scalar today (seam README). Stage A changes nothing. Stage B adds `str<N>` to the seam grammar; `compareSeams` would refuse a producer's `str<a>` into a consumer's `str<b>` when a > b, as a list max would be (UNVERIFIED: how it refuses a list max today; read kit/seam before building). A list of codes crosses as `list<f64, max>`; that is also the way to hand a parser's token stream across.
- **State.** `"str"` is allowed and unbounded (define README:24); a long source in state is checked and hashed every step. The hash is canonical text per field: a 4,000-character source is a 4,000-character scan per step (cheap), a one-megabyte file text is not. **Rule for the draft: keep a large text out of state; read it from `ctx.files` each step** (frozen, not part of the state hash; the package key covers the file's content, key.js:63: UNVERIFIED). Stage B's `str<N>` in state would bound the cost and make N002 say so.
- **Data files.** `text` and `csv` files reach a runtime as strings in `ctx.files.<name>` (run README:105), in `init` and `step`; trusted runtime JS passes them to a Kernel as a `str` argument (a scalar): `ctx.kernels.<slot>(ctx.files.<name>)`. In stage A they enter a CPU Kernel as plain `str` with no bound; the Kernel's cost is bounded by the cell and step budgets, not by a declared N. In stage B the slot's param declares `str(N)` and the host's string is checked at entry. A `json` file is already data: it needs no text reads. **Strip U+FEFF:** the decoder keeps a BOM (content.js:17), so a parser's first code unit may be 0xFEFF (probe 7).
- **Views and data views.** A view's render is host JS and reads strings freely. A view's `reads` and UI lambdas are lowered Bench (define README:153-160 region; whether a UI slot may declare a tier is UNVERIFIED), so reading text there needs stage B; until then the runtime puts derived numbers or lists in state. A text Control's value arrives as `Event<{ value: str }>` and may be parsed in a CPU step only when a runtime is written in the tier (stage 5, parked); today the runtime JS hands the string to a CPU Kernel.

## 6. Emitters

- **Interpreter** (the oracle): `case "codes"` and `case "fromcodes"` in [kit/interp/values.js](../kit/interp/values.js) beside `concat` (line 110); `codes` adds `s.length` to the cell count, `fromcodes` adds the result's length, trapping `cells` like an `array` does. `fromcodes` range errors throw `trap("index", …)` as the item store does.
- **JS emitter:** a prelude function per op (`$codes(s, at)`, `$fromUtf16Codes(xs, a, b, at)`) in the CPU Kernel's `BUDGET_PRELUDE` ([kit/emit/js/budget.js](../kit/emit/js/budget.js), UNVERIFIED contents), so the counters and traps are identical. `$fromUtf16Codes` builds in chunks (spreading a long list into `String.fromCharCode` passes more arguments than an engine allows). Bench Kernels (stage B) emit the same functions without counters.
- **Differential check:** the existing outcome-and-step-count comparison (CPU draft:108) gets `codes` and `fromUtf16Codes` cases, including past-the-end and a lone surrogate.
- **GLSL:** a CPU slot is refused at definition by D035 (define README:28). A Bench kernel (stage B) reaching the LIR holds a list, which has no form: R002 ("it loops over a list…", lir/lower.js:206), and a `str` already reads "a string" (lir/lower-expr.js:77). **No new diagnostic code.** Whether a new `op` kind falls to R002 or crashes in `lowerExpr` is UNVERIFIED (probe 10). [kit/emit/glsl](../kit/emit/glsl/README.md)'s capability check could name it earlier in a sentence; optional.
- **A target that is not these:** wasm (stage 6) gets text as a length and code units in linear memory (CPU draft:89); `codes` is then a copy into the arena, which is what the design says it is.

## 7. Alternatives weighed

| Option | Build | Parser | Why not (or why) |
|---|---|---|---|
| **A. `codes` + `fromUtf16Codes` on plain `str`** (recommended) | 2 ops, 1 need, 2 prelude fns, no type change | scanner by code; AST text by `fromUtf16Codes`; literals compared by loop | smallest; reuses list typing and loop narrowing; copies once per call |
| B. The proposal, `str<N>`, with `length`, `charCodeAt`, `slice`, `indexOf`, `===` first | new type in `typeProblem`, `assignable`, `strictJoin`, `showType`, seams, define, state, `cap`; 5 ops | direct, JavaScript-shaped | a new type across 8 files before anything is unblocked; every op's cost is O(n) un-metered unless charged; collides with unbounded `str` already accepted. Kept as stage B for Bench |
| C. Methods on plain `str` (`s.length`, `s.charCodeAt(i)`, `s.slice(a, b)`, `s.indexOf`, `s.startsWith`, `String.fromCharCode`), CPU draft:30 | 6 ops, a `String` global | most familiar to a model | **cost hole:** `indexOf` and `startsWith` are O(n) but "intrinsics are free" (CPU draft:104): a 10^7-step budget with an O(10^6) `indexOf` per step is 10^13 work, a hang, unless every op is charged. `codes` pays its n once, in cells. Also two ways to read (methods and list) if both ship. Held as the dogfood's second arm |
| D. Trusted runtime JS stays the rule | none | what both legs did | no checked parser, nothing for the playground to edit as a language; the ruling asks for expressible. It remains the escape hatch (CPU draft:134) |
| E. Unbounded strings with code-point units | iterator, decode | friendlier to astral text | needs a surrogate decoder in the language and no JavaScript equivalent of `length`; breaks "means what JavaScript means" |
| F. A `Map<str,_>` of text | see section 10 | | not a string question |

**Smallest option that unblocks both uses:** A. For Grotesk word layout: `word.utf16Codes()`, then `advance[code]` through the data file's number list (a `json` file: already parsed): a loop over a list of numbers; no text op beyond `codes`. For the Packrat parser: `src.utf16Codes()`, a grammar arena (section 9), a `list` memo (section 10), `fromUtf16Codes(codes, a, b)` for token text. Methods (C) are the dogfood's comparison, not the draft.

## 8. Growable lists for a parser: what runs today

Probe: 33 one-lambda cases in the Page Layout CPU slot (`breaks`, `tier: "cpu"`), lowered with `switches.verify` on. **Lowers only**: nothing was run in the interpreter or emitted JS; whether each also computes right is UNVERIFIED (the kit's own cpu-tier tests cover push, pop, item store and recursion, VERIFIED only by README: [kit/lower/README.md:38](../kit/lower/README.md)).

| Written (item `R` = `{ kind: 1, a: 2, b: 3 }`) | Result |
|---|---|
| `xs.push(R)` twice onto `const xs = []` | works |
| `const n = xs.pop(); if (n != null) n.a` | works (a pop is possibly empty) |
| `for (let k = 0; k < xs.length; k++) s += xs[k].a` | works (loop narrowing, no check) |
| `xs[i] = R` (store a whole record) | works |
| `const n = xs[0]; if (n != null) xs[0] = { kind: n.kind, a: 5, b: n.b }` | works: **this is how a field is changed** |
| `xs[i].f = v`, or `n.f = v` through a const item | **L013** `'a' is read-only at run time`; the direct form is also L008 (empty). A record is a value; replace the item |
| `xs[i] += v` (compound item store, numbers) | **L012** `An item store with '+=' is not lowered` (kit/lower/cpu.js:151-153) |
| `const n = xs.push(1)` (push as a value) | **L012** (cpu.js:137-141; README.md:67) |
| `xs.push(…)` with `?.` | S105 (the subset has no `?.`) |
| list of lists: `g.push(r)` where `const r = []` already holds numbers, two inner lists of different lengths | works |
| list of lists: `g.push([1, 2]); g.push([3])` | **L003** `[f64; 1] … needs [f64; 2]`: literals of different lengths do not join (kit/lower/README.md:35) |
| list of lists: `g.push([])` | lowers, then **V002** `'g' holds [unknown; growable, mutable], not [f64; growable]`. **A kit bug under `npm test`** (verify is on) |
| a record whose field is `[]`, `{ kids: [] }` | lowers, then **V002** (same cause). **Kit bug** |
| list of lists: `const q = g[0]; if (q != null) q.push(2)` | lowers, then **V006** `'q' is a const, which cannot change`. Probably intended (a const alias of an item); the lowering accepting it is the bug. UNVERIFIED which side is right |
| a record with a list field built from a literal (`kids: [1, 2]`), or from a growable (`kids: kids`, pushed later) | works |
| `ks.push("a"); ks.push("b")` (two different string literals) | **L003** `This is str "b", but a push onto this list needs "a"`: the item type is the first literal's enum. `ks.push("a" + "")` works (a `+` types `str`) |
| helper `add(nodes, k)` that pushes and returns `nodes.length - 1`, with `const nodes = []` **empty** in the lambda | **L003** `'nodes' is an empty list whose item type comes from its first push, and this read comes before any`: a push inside a helper does not type the list |
| same, but the lambda pushes a root node first | works, as does a helper that walks by index and recurses, and one that replaces an item |
| `memo.push(-2)` in a loop, then `memo[5] = 7` | works |
| sorted insert by shifting with item stores; binary search with `while` | work |
| a growable list returned where `list<f64, 256>` is declared, built with 300 pushes | lowers (the `cap` traps when run: UNVERIFIED) |

Reading for the design: **a list of records of numbers, strings and enums is enough; a list of lists and a list inside a record built from `[]` are not, and two of the refusals are kit bugs to fix before a dogfood** (probe 5). The tier needs no new list rule for stage A; it needs an idiom the doc must teach: push a root node in the lambda, pass the list down, replace an item to change a field.

## 9. The AST: a data structure, not a language feature

**Recommended answer: a buildable data structure, the arena.** A node is a record `{ kind, a, b, c, … }` with a numeric or enum `kind` and child **indices**; the tree is a `list` of nodes; a child index is a number into the same list; traversal is recursion (or a loop with an explicit list as stack) over indices. No recursive type, no sum type, no new IR node.

**Why it unblocks the parser at once.** Section 8: push, pop, item store of a whole record, recursion by index and a helper that grows the list all lower. A node with a variable number of children uses the left-child/next-sibling pair (`first`, `next`) or a span into a second list of child indices; both are number fields. A uniform record needs every field for every kind; the waste is a few numbers per node. Different shapes per kind use a `union` of structs only where an expected list type is declared (kit/lower/README.md:36), which the first stage does not need: a uniform struct works.

**Recursive record types, weighed.** A type that holds itself (`node = { kind, kids: [node] }`) would cost, UNVERIFIED unless noted:

| Place | Cost |
|---|---|
| `sameType`, `canonical` for types | `sameType` compares canonical JSON (types.js:73-84): a cyclic type has no finite JSON, so types need names and a table |
| `holdsGrowable`, `holdsMutable`, `numberLeaves`, `mixesNumbers`, `substitute`, `showType`, `typeProblem` | each recurses by structure (types.js:18-38, 336-358, 54, 262): each needs a visited set |
| `assignable`, `strictJoin`, the call-site join | recursion on both sides; equi-recursive subtyping is a design of its own |
| State: `checkState` paths, `canonical`, `stateHash` | `text()` recurses on value depth (key.js:19-28): a left-leaning 10,000-deep AST overflows the JS stack in the content key and the hash. A flat arena has depth 2. The playground README already records a stack-depth nondeterminism (N003) from exactly this ([scripts/playground-trial/README.md](../scripts/playground-trial/README.md), Traps) |
| Seams | the grammar has no recursion (seam README); `list<T, max>` of records works |
| Emit | JS objects are fine; wasm needs pointers and a heap |
| Budget | a recursive value built by recursion costs depth; the arena costs cells |

Sum types (`type Expr = Num | Add(Expr, Expr)`) are sugar over the arena plus a tag; a later stage may generate the arena from them, which keeps this stage's IR unchanged. **First stage that unblocks the playground parser: the arena with a uniform struct.** Revisit sum types only if the dogfood reports the arena painful (a leg's difficulty and the amount of index bookkeeping are the measure).

**Depth is the real limit, not the AST.** The default call depth is 372 (interp README:23). A PEG interpreter recurses through several rule frames per nesting level; the playground's deep case is 100 nested parentheses through six rules ([playground README](../scripts/playground-trial/README.md)), about 600 frames, over 372. UNVERIFIED (probe 1). Two ways out: write the interpreter with an explicit stack in a list (loops are free of depth: this is the arena pattern again), or raise `maxDepth` per slot (a host may lower a budget, never raise it silently: CPU draft:112).

## 10. A bounded map or symbol table

**Smallest option: no new type.** Three patterns, all lowering today:

1. **A number-keyed table is a list index.** The PEG memo is `memo[rule * (n + 1) + pos]`, prefilled by a loop with a sentinel (probe: `memo.push(-2)` then `memo[5] = 7` works; CPU draft:43 uses this form). No hashing, no map.
2. **A string-keyed table is a sorted list of keys and a parallel list of values**, found by binary search with `<` and `===` on `str` (both exist: verify-rules.js:208, 217). A symbol table of 1,000 names inserts by shifting (an item-store loop, about n/2 steps) and looks up in about 10 steps; 10^3 inserts cost about 5 * 10^5 steps of the 10^7 budget. Keys must be `str`-typed values, not two different literals (section 8, L003): a key from a param or a `+ ""`.
3. **A short table is a linear scan** over a list of records `{ name, value }`.

**Built-in `map<K, V, N>`, weighed.** `K` in `f64`/`str`, `V` any value type, `N` a declared max: operations `get(k)` (possibly empty), `set(k, v)`, `has(k)`, `size`. Cost: a new IR type and four ops; hashing or ordering for `str` keys (the order must be the same in every engine: `<` by code unit is); an iteration order (insertion) for the canonical state text, or no iteration; a place in `checkState` and in the seam grammar; a `cap` when full (`capacity` trap) and mutation semantics (a map is a mutable reference like a growable list: L020 and join rules again, kit/lower/README.md:38). That is a stage of its own. **Not first stage.** Un-park when a dogfood leg writes the sorted-list lookup more than once, or its steps dominate the budget (probe 4).

## 11. What must be verified before building, and the dogfood

**Probes** (each a `scripts/feasibility/` file, run, its figures put in the doc that records them):

1. **PEG depth.** Frames per nesting level of a rule-table interpreter vs depth 372 at 100 nested parentheses; the explicit-stack alternative's step count.
2. **`utf16Codes()` cost.** Cells and wall time for 4,000 characters and 1,000,000 (interp and emitted JS), and a per-keystroke reparse.
3. **State hash of an arena.** `stateHash` and `checkState` time for 1,000 and 10,000 nodes of four numeric fields, per step; and the stack depth at which a nested value overflows `canonical` (key.js:19-28), to size the argument for the arena.
4. **Un-metered O(n).** A loop of `===` or `<` on two 1 MB strings: wall time per step. Decides whether comparisons need a work charge (or a string-length ceiling at entry).
5. **The V002 and V006 kit bugs** of section 8: fix with regression tests first (list of lists; a `[]` field in a record); then rerun.
6. **Item type from the first literal** (`ks.push("a"); ks.push("b")`, L003): rule or bug? A one-line fix is to type a pushed string literal `str`.
7. **BOM and surrogates.** A `text` file with a BOM reaching a Kernel; `fromUtf16Codes` of a lone surrogate through `canonical`, `stateHash` and `JSON.parse(JSON.stringify(...))`.
8. **Chunked `fromUtf16Codes`** with 10^6 items in V8, JavaScriptCore and SpiderMonkey where available (the CPU depth probe, `scripts/cpu-depth`, has the engines: [kit/interp/README.md:23](../kit/interp/README.md)).
9. **The arena run, not only lowered:** the section 8 arena cases executed in the interpreter and emitted JS, differential, with a cell trap and a depth trap.
10. **LIR on a new op:** a Bench kernel (stage B) containing `codes` through `emitGlsl`: R002, or a crash.
11. **f32 Dialect:** `utf16Codes()` items typed f32 in a Dialect with `numberType: "f32"`; arithmetic against its f32 values.
12. **Cross-engine Number::toString** for `"x" + n` over a sample of doubles, where more than one engine is at hand.

**Dogfood** ([the local ruling](../CLAUDE.md), "Dogfood our own designs"; tiers per the dogfood rule: Sonnet and Haiku, never Opus; blind legs get the kit's docs: START.md, API.md, the task, the rules, `check.sh`). Build the stage A harness first (the draft's surface plus the section 8 idioms as a doc page of placeholders, `<xs>.push(<node>)` style, no worked parser); then six legs:

| Leg | Who | Task | Notes |
|---|---|---|---|
| P1, P2 | Sonnet, Haiku | the playground's PEG parser and evaluator, parse and eval **in a CPU slot**, AST as an arena, memo as a list | the rung 3 task and checker ([scripts/playground-trial](../scripts/playground-trial/README.md)), changed to forbid the runtime parse |
| G1, G2 | Sonnet, Haiku | **non-game leg:** Grotesk word layout: a typed word to glyph positions, advance widths from a data file, kerning, line breaking at a width, in a CPU slot | the rung 2 checker's text path ([scripts/grotesk-trial](../scripts/grotesk-trial/README.md)) |
| P3, P4 | Sonnet, Haiku | arm C: the same playground task against the methods surface (`s.length`, `s.charCodeAt`, `s.slice`) | settles A against C; skip if A passes |

**Strict, checkable rules** (a program decides; add each to the checker):

- R1. **No text in trusted JS.** The runtime file may pass a string to `ctx.kernels.<slot>` and receive its result; it may not call `charCodeAt`, `codePointAt`, `slice`, `substring`, `split`, `match`, `indexOf`, `replace`, `RegExp`, `JSON.parse` or index a string (a scan of the file's syntax tree with kit/parse).
- R2. **The parse and the evaluation are Kernels** with `tier: "cpu"`, both in the Program's text; the kit reports no `L…`, `V…` or `D…` diagnostic.
- R3. **The AST is an arena:** one `list` of records with a tag and index fields, no other list of lists; the checker reads the lowered type and reports a recursive or nested-list node.
- R4. **A memo is a list** indexed by number, and a symbol table is not a built-in map (there is none).
- R5. **Behavior:** the reference inputs parse and evaluate to the reference results; an edited grammar changes what parses (the rung 3 mutation); the 100-deep case and the 2,001-character sum finish with no trap (a trap N015 on a reference input is a design finding, not a failure); the Kernel's interpreter result equals its emitted-JS result and step count (differential).
- R6. **Evaluation not coupled to a rule's name:** rename a rule in the grammar; the evaluator reports "no rule", never a silent value (the rung 3 finding).
- R7. Grotesk: a layout of the reference words equals the reference's glyph positions within 1e-9; width and kerning come from the data file only (no host measuring).

Each leg reports difficulty, what it guessed, and every point where a rule or doc misled it. **The size of the massage is a finding** ([the local ruling](../CLAUDE.md)); change the design, then rerun a leg.

> **Renamed 2026-12-01, Ben:** the operations are `s.utf16Codes()` and `fromUtf16Codes()`, explicit that they give UTF-16 code units, not code points, and leaving `codePoints` free for a later stage. Spellings elsewhere in this draft follow.

> **Built 2026-12-01, leaf `u7FIlc` (stage A only).** `s.utf16Codes()` and `fromUtf16Codes(xs, a, b)` exist in the CPU tier through lowering ([kit/lower/text.js](../kit/lower/text.js)), the IR (`codes`, `fromcodes`, the `text` need), the interpreter, emitted JS and the LIR refusal (R002 naming text; D035 for a GLSL slot is unchanged). Open questions 3 to 8 were settled with the recommended defaults: spelling as Ben's rename; `fromUtf16Codes` wraps as JavaScript does; no `s.length`; a text Control keeps counting code points (document N >= 2M); stage 2 of `wCaxl0` un-parked. Decisions where the draft was silent: `fromcodes` takes two or three operands (an omitted `b` is not a second read of `xs`); a Bench use is L012; `fromUtf16Codes` needs `xs` to be a list of the Dialect's own number type, and the free name passes kit/define's B008 rule with no declaration. **Probe 4, decided: charge.** Two distinct equal 1 MB strings compare in 35 µs in V8 (`===` and `<` alike; the probe is a throwaway script in the session scratchpad, `u7FIlc-probe4.mjs`, which builds both strings with `fromUtf16Codes` in a CPU kernel and compares them 200 times, plain and emitted: 40 to 75 ms for the 200 compares and both builds, the interpreter 11 to 39 ms), so one compare per step at the 10^7-step budget is about six minutes at 1 MB and an hour at the 10-million-unit cell ceiling. A ceiling at entry has no place to stand (a host string is not counted, and `+` is not metered), so a CPU-tier comparison of two plain `str` operands costs one extra step per 256 units of the shorter, rounded down, by the interpreter and by emitted JS (differentially tested); an enum or a literal operand is O(1) and free, and a string under 256 units costs nothing extra. Probe 11 (f32) is covered by a test; probes 1, 2, 3, 7, 8 and 12 are not run here.

> **Arena rules, 2026-12-01, leaves `DoeCyA` and `DCeXgz` (decided and built; from [the stage A findings](2026-12-01-strings-stage-a-findings.md)).** The four blind legs hit four rough edges in how a parser's helpers share one arena. Each was reproduced first (lowering through `lowerLayout` and `lowerText`; the tests are `kit/lower/test/arena-helpers.test.js`, `loop-alias.test.js` and `growable-strings.test.js`). The rule chosen for each is the smallest that makes the idiom behave as its nearest working neighbor already does; none adds syntax or changes what a program means, so none was a taste question.
>
> 1. **A list a helper changes is growable at the caller (was L020).** A list literal, copy or empty list bound to a local is growable and mutable when the lambda changes it (a push, pop or item store) or hands it whole, as a bare name argument, to a top-level helper whose parameter that helper changes. A helper's signature carries `changes[i]` (a push, pop or store on that parameter, or a hand-off of it to a helper that does); it is learned in an earlier pass of the signature fixpoint, so any chain of helpers counts. Passed to a helper that only reads it, a literal stays read-only. Options passed over: make every list literal handed to any helper growable (a Bench slot that passes `[1, 2, 3]` to a helper would then pay a `heap` need, so it is refused); infer growability from the callee's whole body rather than its own parameters (a struct or alias holding the list is not followed: the same limit `changedLater` already has for aliases); an `owned`/`mutable` annotation (new syntax).
> 2. **An empty list takes its item type from the first push anywhere on it (was L003 on a read before the first push).** Unchanged: the first push in source order types it. New: the item type each empty literal got is carried to the next pass (`sigs.lists`, keyed by slot and offset), so a read that comes earlier in the source (a loop that reads what it later pushes) is typed from the start; and a helper that pushes onto a parameter reports the item type pushed (`sigs.methods[key].pushes[i]`), so an empty list handed to it takes that type at the call. An empty list nothing ever pushes onto (here or in a helper) is still L003. Options passed over: a typed empty literal such as `[] as <record>` (new syntax, and the plain-JS subset has no type annotations); seeding with a dummy item (what the legs did; it puts a fake element in the data); typing an empty list from the lambda's declared result only (does not cover an arena that is not returned).
> 3. **One cap rule at every bounded boundary.** A growable list is capped (`cap`, a `capacity` trap when longer) wherever a list with a max is expected, whether it came from an inline expression, a helper's return, or a field of a record a helper returned. A record value holding growable lists, where a record with bounded ones is expected, is rebuilt field by field with each list capped (the same key set required; a record that still does not fit is the old L003). Not crossed: a list's items and optionals or unions (a list of records that each hold a growable list stays L003). Options passed over: a deep cap through every container (more IR, no leg needs it); refusing the helper-built form to match "inline" (the inline form is what the draft promised).
> 4. **Record fields widen like a `let` (`DCeXgz` a).** A string literal in a record field is `str`, not the literal, in a `let` that is assigned again, in the item of a list the lambda grows and in the first push onto an empty list (`widenLiterals`, kit/ir/types.js; a Dialect's declared enum is nominal and is not widened). The verifier accepts the widened form.
> 5. **The const alias in a counted loop was already narrowed (`DCeXgz` b: the brief's premise was wrong).** `const nd = nodes[i]` is not empty inside `for (let i = 0; i < nodes.length; i++)`. What the legs hit is the loop's un-narrowing rule: any call in the body handed a mutable list (even an unrelated one, or the list itself to a helper that only pushes) ends the narrowing, because a callee might pop this list through an alias; a push alone, and a store into any list, do not. That rule is conservative by type, not by what the callee does. A sound refinement (a call counts only when an argument can reach a list of this list's item type) is the option left for later; it touches the verifier's `countsTo`, so it is not built here. The docs now say what counts. `break` and `continue` exist in both tiers (documented).

## 12. Open questions for Ben (flagged; the draft recommends)

1. **Stage A first, `str<N>` as stage B?** (Recommended.) Or build `str<N>` now, with the methods Ben listed, and accept the new type across the IR and the seam grammar.
2. **Is Bench read-only text worth stage B?** It costs the bounded type and `str(N)` declarations; it buys text in views and Bench lambdas. Ben called it optional; the draft says wait for a Bench consumer.
3. **Spelling:** `s.utf16Codes()` and a global `fromUtf16Codes`, or `s.utf16Codes()` and `xs.text(a, b)` (a member of a list of numbers, no global), or intrinsics a Dialect declares. Recommended: `s.utf16Codes()` and `fromUtf16Codes` (the kit owns two names).
4. **`fromUtf16Codes` of a number outside 0..65535:** wrap as JavaScript does (recommended: the emitter is native) or trap `argument` (a new trap kind, safer).
5. **Add `s.length`** (O(1), no copy) in stage A? Recommended only if a dogfood leg asks; it is one more op in every emitter.
6. **A text Control counts code points; a bound counts code units.** Change the Control to count units (a behavior change to a documented rule), or document N >= 2M.
7. **Charge O(n) comparisons?** Probe 4 decides; if hanging is possible, either charge steps per 256 units or put a string-length ceiling at entry. A ruling on the budget's meaning, not a taste question.
8. **The wCaxl0 note:** stages 3 and 4 stay parked; stage 2 is un-parked by this ruling. Confirm.
9. **Arena first, sum types later** (recommended), or recursive record types now (section 9: about eight type functions and the state hash change).
10. **No map type until the dogfood asks** (recommended), or build `map<K, V, N>` now.

## Report

**Files read:** project/agents/subagent.md; kit/define/README.md lines 1-74 and a grep of lines 75-237; kit/lower/README.md (all); kit/lower/cpu.js (all); kit/docs/lambdas.md (all); kit/ir/types.js (all); kit/ir/verify-rules.js lines 1-260 plus greps; kit/seam/README.md; kit/build/key.js; kit/run/README.md by grep; kit/run/control-input.js and part.js (excerpts); kit/interp/README.md and kit/emit/js/README.md by grep, kit/interp/eval.js, coerce.js, values.js (excerpts); kit/emit/js/emit.js (greps); kit/lir (greps); kit/package/content.js (grep); project/2026-11-27-cpu-tier-draft.md (about 40 percent, by section and grep); project/2026-11-27-sketch-feasibility-findings.md (sections on Grotesk, Book, playground); project/2026-12-01-rungs-2-3-6-findings.md (all); scripts/playground-trial/README.md (lines 45-60); `job show wCaxl0`. Probes run: the two scratchpad scripts and two node one-liners (section 4).

**Not verified:** anything marked UNVERIFIED above, chiefly: whether any probed case computes correctly (all were lowering-only); `needs.js`, `budget.js`, `ir.d.ts`, `kit/ir/verify.js` (how a profile gates an op), `checkState`'s string handling, `compareSeams` on a list max, whether a UI slot takes a tier, whether kit/run checks slot arguments against a declared max, the package key covering data files, Number::toString across engines, all cost figures (no probe 2, 3, 4 run), and the rest of the CPU draft (about 60 percent unread, including its sketches).

**What in the brief is wrong or incomplete:** (1) The CPU tier draft already decided text (UTF-16 code units, a `text` need, stage 2) and priced it; the brief treats strings as undesigned. (2) `str` is already an unbounded type that Bench concatenates and compares, so "concat only into a bounded string" is a breaking change unless `str<N>` coexists with `str`. (3) The GLSL refusal already exists (R002, plus D035 for a CPU slot); it needs no new diagnostic code, and `list<T,N>` is the seam's spelling, the IR's is `{ list, max }`. (4) `json` data files arrive parsed, not as strings; only `text` and `csv` do; and a BOM is kept. (5) A text Control counts code points, not code units. (6) kit/define/README.md has no "CPU tier section": the tier is one bullet (line 28). (7) The job `wCaxl0` note parks stages 2 to 4, which the ruling overrides for stage 2 only. (8) The scope addition's "list of lists" and "push of a record" do not behave as one would assume: two kit bugs (V002, V006) were found by the verifier, and `xs[i].f = v` is L013 by design, not L012 as the addition guessed.
