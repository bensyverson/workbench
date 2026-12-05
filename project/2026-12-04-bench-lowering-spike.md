# Spike: where checked Bench lowers

*2026-12-04, session 45, leaf `66euya` (spike45). The spike [the Bench stage 1 plan](2026-12-04-bench-stage1-plan.md) schedules beside the parser. An investigation; no code was written or run. Inputs: [round 9 of the Bench draft](../scripts/bench-lang-trial/drafts/round9/bench.md) (being promoted to `kit/bench/LANGUAGE.md` unchanged), [the native-definitions design](2026-12-04-bench-native-definitions-design.md) (section 6), [the language foundations](2026-12-04-bench-language-foundations.md), [the CPU tier draft](2026-11-27-cpu-tier-draft.md), and the READMEs and types of kit/ir, kit/lir, kit/lower, kit/interp, kit/emit/js and kit/emit/glsl. A claim that cites a file was read there; the rest is design or inference, and the line counts are estimates.*

## The question

The design says stage 1's checked Bench lowers to the kit's IR. That IR has no integer value types (a sized integer is a store rule on a place: `Coerce` in [`kit/ir/ir.d.ts`](../kit/ir/ir.d.ts)), no maps or sets, no failure values, and growable lists only as a CPU-tier need. Should kit/ir grow to take checked Bench, should Bench lower to a stage of its own (between its checked tree and kit/lir), or something else? AGENTS.md's ruling applies: package code must end up able to lower to any backend (C, wasm, GPU), with no lasting JavaScript escape hatch.

## The short answer

**Bench gets its own core IR, below its checked tree. kit/ir does not grow to take it.** The new IR lowers to the backends directly: to JavaScript by a new emitter, to GLSL through kit/lir (which gains a second input), and later to C and wasm through the memory LIR the CPU tier draft already calls for. kit/ir keeps serving the JavaScript lambda path until the design's section 6 deletes that path; then kit/ir retires and Bench's IR is the kit's only core IR.

The reason is not the number of missing features. It is that **kit/ir means JavaScript, and Bench does not**. On the same node the two languages disagree:

| Node or rule in kit/ir | What it means there | What Bench needs |
|---|---|---|
| `index` | possibly empty: out of range gives `undefined` | `xs[i]` traps out of range; `get(i)` is the optional |
| list `push`, `setItem` on a local | the CPU tier's lists are references: `b = a; b.push(1)` changes `a` (the CPU tier draft, "The tier's values") | every value is copied on assignment; there are no references |
| `eq` on lists and structs | verifies, but emits JavaScript's `===` (identity); lowering refuses it (L003) | `==` compares contents for every type, vectors included |
| `store` with a `Coerce` rule | a sized integer truncates, clamps, then wraps, silently (kit/interp's `coerce.js`) | `u8(<n>)` traps unless whole and in range; `+` traps on overflow; wrapping is its own operator |
| `band`, `shl`, … | take f64s and go through int32 | take a sized integer type and give the same type |
| `lt` on two `str` | JavaScript's order, UTF-16 units | code-point order |
| `{ opt: { opt: T } }` | refused (V003): an optional never nests | "any type may be optional", so a generic `T?` at `T = int?` is `int??` (see Spec gaps) |
| types | structural and inline (`{ struct: … }` holds its fields' types): a type cannot name itself | records and unions are nominal and may be recursive |
| `undef`, `truthy`, `global`, `method`, `{ ref }`, `{ obj }`, effects, totals | JavaScript's empties and truthiness, DMG entities, Dialect handles | none of these |

Growing kit/ir to take Bench would put a second meaning on `index`, `eq`, `store`, the list nodes and the bitwise operators, told apart by a flag on the Kernel. That is the bool the house principles warn about (a flag named for one consequence, reused to gate the others), across about 5,000 lines of kit/ir, kit/lir, kit/interp, kit/emit and kit/query that would each have to read it. A separate IR costs a second set of types, a verifier, a printer and an interpreter, about 2,500 to 3,500 lines, but every line of it means Bench.

**This is a large change, so by the stage 1 plan's own rule it is a design pass with Ben before any lowering is written.** It also confirms the plan's first call: a tree-walking interpreter over the checked tree is the right first runtime, because kit/ir cannot take Bench with small changes.

## What kit/ir already gets right, and Bench's IR should share

> Correction (2026-12-04, session 47, [the IR design](2026-12-04-bench-ir-design.md)): these carry over as designs, not by import. Under one Rust core, `Trap` and the budget live in `bench-rt` and `Need` in `bench-ir`.

Two IRs must not grow twin definitions of the same thing (the "one struct across a seam" principle). These carry over by import, not by copy:

- **`Span`, `Trap`, `trapError` and `DEFAULT_BUDGET`** ([`kit/ir/trap.js`](../kit/ir/trap.js)). Bench's traps add kinds (`overflow`, `divide`, `convert`), so `TrapKind` grows in one place.
- **`Need` and `NeedKind`** (ir.d.ts): the per-function list of CPU-only features, summed through calls, is how the kit already marks what a GPU can never take. Bench's IR computes the same list. `fnref` is not needed (lambdas are specialized; below).
- **`VecType`**, the JSON form's conventions (no `Infinity`, `NaN` or `-0` in literals: V012) and the line map's shape.
- **The text helpers** in [`kit/ir/text.js`](../kit/ir/text.js) where UTF-16 is what is meant (`<s>.units`, `String(units:)`).
- **kit/lir and kit/emit/glsl unchanged below their input.** The LIR is already explicit about what GLSL lacks (no f64, R001; no lists, strings or structs, R002; no recursion, R004).

## The construct table

Columns: how the construct would lower to **today's kit/ir**; what **an IR that takes Bench** must have (Bench's own IR, by the recommendation; the same list if kit/ir grew instead); and what each **backend** then needs. "GPU: never" marks what no shader can take, whatever the IR.

| Construct | Today's kit/ir | The IR must have | JS | GLSL (through kit/lir) | C / wasm |
|---|---|---|---|---|---|
| `int` (int32), overflow traps | none: an f64 with a store rule that wraps silently | value types `i32`, `u8`, `u16`, `i16`, `u32`; one `add`, `sub`, `mul`, `neg`, `abs` per type that traps `overflow` | a number checked after each op; trapping `mul` is exact enough (a product in int32 range is exact in f64, one outside traps either way) | `int` (LIR has `i32` with compares only: add arithmetic). **GPU cannot trap**: a trapping op is refused unless a range proof removes the check (the parked range analysis) | `int32_t` with `__builtin_*_overflow`; wasm `i32` plus explicit checks |
| `u8`, `u16`, `i16`, `u32` | a store rule (`Coerce` has no `u32`) | the same ops per width; conversions: widening exact, narrowing traps `convert` | numbers with range checks; `u32` via `>>> 0` | no 8- or 16-bit ints: `int`/`uint` masked; `u32` as `uint` | native widths; wasm `i32` with masks |
| `+% -% *%` (wrapping) | none (bitwise ops wrap through int32 by accident) | `addw`, `subw`, `mulw` per type | `(a + b) \| 0`, `Math.imul`, masks | native for `highp int` (GLSL ES 3.00 wraps on overflow, as I read the spec; not checked here) | unsigned arithmetic then a cast (signed overflow is undefined in C); wasm wraps natively |
| `+\| -\|` (saturating) | none | `adds`, `subs` per type | compare and clamp | `clamp` on a widened value | compare and clamp |
| `/` truncating, `%`, division by zero | f64 `div`, `rem` | integer `div`, `rem` trapping `divide` (and `overflow` for `INT_MIN / -1`) | `Math.trunc(a / b)` (exact for int32 operands) plus checks | refused unless proven nonzero (GPU cannot trap) | `/` with checks; wasm `i32.div_s` traps natively on both |
| bit ops, shifts | f64 through int32 | per integer type; the shift count rule stated (see Spec gaps) | JS operators plus masks | native | native, with the count masked as Bench says |
| `f64` | `f64` | the same | native | **GPU: never** (R001), except a literal or uniform narrowed on the spot | native; `-ffp-contract=off`, no fast-math (foundations §10) |
| `f32` | `f32`, rounded each op | the same | `Math.fround` after each op (kit/emit/js already does) | native | native `float`; `FLT_EVAL_METHOD == 0` |
| conversions `int(<x>)`, `f64(<n>)` | `f32`/`f64` ops only | `conv` per pair, trapping `convert` when not whole or out of range | check then convert | LIR's `conv` (truncates); the trap needs a proof or is refused | check then convert |
| math functions, rounding by rule | Dialect intrinsics with a `ref` (kit/interp) | calls into Bench's own library, written in Bench and lowered like any function (the stage 1 plan's math leaf) | the lowered library; until it exists, the host's `Math`, which differs across engines | the lowered library, within the GPU tolerance (foundations §10) | the lowered library; never libm |
| `bool`, `if`, `&&`, `\|\|`, conditions | `bool`, `cond`, `and`, `or`; `truthy` | the same, with no `truthy` | native | native | native |
| `Char` | none | a type of its own over `u32` (a code point) | number | `uint` (but no strings to take one from) | `uint32_t` |
| `String` | opaque `str`; `concat`; UTF-16 `codes`/`fromcodes` (the `text` need) | `str` with operations by unit: `chars` (code points), `units`, `utf8`, `String(units:)`, `String(utf8:)`; code-point compare; interpolation; number formatting (shortest round trip, `:.n`, `:,`) as library calls | JS strings; code-point iteration; `String(x)` and `toFixed` already give the spec's digits | **GPU: never** | a runtime string (one encoding chosen once, UTF-8 likely), reference counted; shortest round-trip formatting needs its own code (a Ryu-style routine, or wasm imports the host's: CPU tier draft §5) |
| `[T]` growable | CPU tier only: `grow`, `mut`, `push` on a local, references | value lists: `push`, `removeFirst`, `removeLast`, `truncate`, `swapAt`, item store, each on a **place** (a local, a field path, a map entry), with copy-on-write explicit or implied | arrays with a copy-on-write flag (foundations §6), or copy at assignment | **GPU: never** (needs `heap`) | reference counting with copy-on-write (foundations §6; replaces the CPU tier draft's arena, which assumed references) |
| `[T max n]` | `{ list, max }`, read-only outside temporaries | a capacity on the type, `push` past it traps `capacity` (see Spec gaps) | array plus a length check | a fixed array `T[n]` plus an `int` length; GLSL arrays copy on assignment, which is Bench's own rule | inline array plus length |
| list functions (`map`, `filter`, `sorted`, `reduce`, …) | queries inlined as `each` loops (kit/lower) | ordinary library functions in Bench, specialized per lambda | lowered library | only where the result is bounded; `sorted` needs a bounded sort | lowered library |
| `[K: V]` maps | none | a map type: insertion-ordered, keyed by content (records, lists, tuples as keys), read `get` giving `V?`, the `default:` place, `remove`, iteration | `Map` keyed by a canonical encoding of the key (a primitive as itself) | **GPU: never** | a runtime hash map with structural hash and equality, reference counted |
| `Set<T>` | none | a set type, the same rules | `Map`/`Set` the same way | **GPU: never** | the same runtime as maps |
| `Bytes` | none | a packed list of `u8` | `Uint8Array` with copy-on-write | **GPU: never** | byte buffer |
| tuples | none (lowering refuses mixed array literals) | product type with positional fields (or a struct with fields `0`, `1`) | array or object | struct | struct |
| records | structural inline `struct` | **named** record types in a type table, so a record may hold `[<itself>]` | object | struct, non-recursive only | struct; a recursive field behind a reference-counted list or box |
| `with`, field assignment `r.f = v`, `xs[i].f = v`, `r.m[k] = v` | struct rebuilt (as a vector component is) | updates on a place path, lowered to a read, a rebuilt value and a write back | copy-on-write update | struct assignment (value semantics are native) | in place when the count is one |
| enums | string `enum` (`declared` is nominal by members only) | named enum, compared by tag | small int or string | `int` | `int` |
| unions, recursive included | untagged `union` (a join, as a draw list's ops) | **tagged** unions: make a case, test a case (`is`), take a case apart (`match`), each case's fields; recursive through the type table | object with a tag | non-recursive only: a tag plus the cases' fields in one struct; **GPU: never** for recursive ones | tagged struct; recursive cases boxed and reference counted |
| `match` (enums, unions, ints, `Char`, strings, `.ok`/`.failed`) | `if` chains | a `switch` on a tag or value, with exhaustiveness already checked | `switch` | `switch` on `int`; strings never | `switch` |
| optionals and narrowing | `{ opt }`, `present`, `??` as `cond` over a temp; narrowing by type | `opt` (nesting allowed, or flattened by a stated rule), `some`/`none`, `present`, `unwrap`; narrowing is the checker's job, so the IR carries a plain checked "take the value" | `null` for `none`; a nested optional needs a box | struct `{ bool has; T v; }` | tagged struct, or a sentinel where the type has one |
| failure (`fails`, `fail`, `try`, `match .ok/.failed`) | none | a function's result is a two-case union (ok, failed); `try` is "test, return the failure, else take the value", written out by lowering | plain values: no exceptions, so traps stay the only throw | only `fails <E>` with a GPU-able `E`, and the plain `fails` carries a `String`, so in practice refused | tagged result struct |
| `inout` | none (a call returns one value; `push` names a local) | a parameter mode: copy-in, copy-out at every return, the failing one included (changes stay: "a failure undoes nothing") | copy-in, copy-out (return the new values beside the result) | native `inout` (copy-in, copy-out: the same rule) | a pointer (the overlap rule already rules out aliasing, as Swift's exclusivity does) |
| generic functions | `tvar` in a Dialect's signatures only | none: the checker resolves type arguments, and lowering makes one copy per type (the language says so) | one copy per type | the same | the same |
| lambdas passed, kept in a local `let`, never stored | inlined query callbacks only; `fnref` planned, not built | none at run time: each lambda is specialized into the function it is passed to, its captures (read-only, by value) passed as extra arguments. A specialization that would not end (a recursive function passing itself a new lambda each level) falls back to defunctionalization: a union of the lambdas that reach the parameter and one `apply` switch | no closures emitted | the same, so a lambda costs a shader nothing | the same |
| builder values holding functions (stage 2) | `kernels.<slot>` | known at build time, so `p.<field>(…)` specializes like a passed lambda | — | — | — |
| vectors `vec2..4` | `VecType`, `vec`, componentwise ops; `eq` refused; no dynamic index | the same, plus `==` and `v[<i>]` with an index trap | arrays (kit/emit/js today) | **f64 vectors: never** (R001); the spec has no f32 vector (see Spec gaps) | struct of components |
| `for`, `while`, `break`, `continue`, ranges | bounded `for`, `each`; `while` and `run time` bounds in the CPU tier | the same; loops not provably bounded record `loop` | native | bounded loops only; `while` never (the kit gives a shader no budget) | native |
| recursion | the `recursion` need (CPU tier), L007 elsewhere | the same need | native | **GPU: never** (R004) | native, depth counted |
| top-level constants (any pure expression) | baked constants, copied at each use | computed once at build time by the interpreter and carried as **literal values of any type** (a map, a record, a list) | literal | uniform or baked, if GPU-able | static data |
| traps | `steps`, `depth`, `cells`, `index`, `capacity` | add `overflow`, `divide`, `convert`; `index` covers `removeFirst` on an empty list | `trapError` (shared) | **GPU: never**: a trap must be proven unreachable, or the function refused | a trap routine with the same `{ kind, span, function, line }` |
| budgets (steps, depth) | counted in kit/interp and emitted JS for CPU-tier Kernels | the same units; a `cells` budget for value copies and growth needs deciding (the spec names only steps and depth) | the CPU tier's `$step`/`$enter` prelude ([kit/emit/js/budget.js](../kit/emit/js/budget.js)) | none: bounded by types | counters at loop heads and calls |

**What a GPU can never take,** by the table: `f64` values and vectors of them, strings and `Char` sources, growable lists, maps, sets, `Bytes`, recursive records and unions, recursion, unbounded loops, plain `fails` (a `String`), and any operation that can trap unless a range proof removes the trap. What it can take, given the IR above: `f32`, integers (with care for 8- and 16-bit widths), `bool`, enums, non-recursive records, tuples and unions, optionals, `[T max n]`, bounded loops, generics and passed lambdas (both gone after lowering), and `inout`.

> Correction (2026-12-04, session 47, [the IR design](2026-12-04-bench-ir-design.md)): two need kinds are added, `f64` and `trap`. The checker refuses a `gpu` lambda from its summed needs before lowering, so a callee's `f64` or trapping `+` has to show up as a need.

**How the kit already marks those needs**, and how Bench's IR keeps it: a Kernel's `needs` (`loop`, `recursion`, `heap`, `text`, `fnref`; ir.d.ts) summed through calls; the verifier's two profiles (V013); a Dialect slot's `tier` (kit/define refuses `tier: "cpu"` on a GLSL slot, D035); the GLSL capability check (T001); and the LIR's refusals (R001 f64, R002 a value with no form, R004 recursion, R006 `%` on f32). In Bench, the design's `gpu (<P>) -> <R>` on a slot's type (section 2.8, rule 7) is the marking, and the checker can refuse a lambda for it from the same summed needs before any lowering. No new need kind is required: maps, sets and growable lists fall under `heap`, strings under `text`, and `fnref` drops out because lambdas are specialized. A trap is not a need either: refusing an unproven trapping op belongs to the GPU lowering, as R001 does for f64.

## Recommendation

**Build Bench's own core IR in stage 1b, lowered from the checked tree, and treat it as the kit's next core IR, not a second permanent one.**

1. **The stage.** Checked tree → (monomorphize, specialize lambdas, write out `try`, `inout`, `??`, method calls and compound assignment) → **Bench IR** → backends. It is typed, every node has a span, every function lists its `needs`, types live in one named table (so records and unions may be recursive), and it holds values only. It has its own verifier (every diagnostic a kit bug, as kit/ir's), printer, JSON form, and a small interpreter: one interpreter per stage, compared with the one above it, as CJI does (the passes and IRs note) and as foundations §5 asks.
2. **The backends.** A JavaScript emitter from Bench IR, held bit for bit to the interpreter, traps and step counts included, as kit/emit/js is held to kit/interp today. A second input to kit/lir, from Bench IR's GPU-able subset, so GLSL takes Bench `gpu` lambdas; kit/lir gains integer arithmetic (it has `i32` compares only) and nothing else. C and wasm come later through the memory LIR (CPU tier draft §4 and stage 6), with reference counting and copy-on-write (foundations §6), after stage 4 as Ben ruled.
3. **kit/ir's future.** It keeps serving JavaScript lambdas, unchanged, while both front ends live. When section 6's retirement criterion deletes the JavaScript DSL path, kit/lower (JavaScript → kit/ir) goes with it, kit/lir reads only Bench IR, and kit/ir, kit/interp and kit/emit/js retire. No feature goes into kit/ir for Bench in the meantime (the design's "neither front end gets a feature the other lacks" is about Programs, not IRs).
> Correction (2026-12-04, session 47, [the IR design](2026-12-04-bench-ir-design.md)): the real seam is persistence and hashing, not the output frame. Bench values never cross the wasm boundary as Bench values; the frame carries host-shaped buffers. There is also no JSON form of the IR, because the IR never leaves the core.

4. **The seam that is real.** The two IRs never meet inside one function: a JavaScript Program's lambdas and a Bench package run side by side under kit/run. They meet at **values crossing kit/run**: state, ports, records and what a JavaScript view reads. That encoding (how a Bench map, union, optional, `u8` or `Char` looks to JavaScript, and back) is one shared definition both sides import, and it belongs in the design pass.

**Why this serves the ruling on escape hatches:** every Bench construct has a route to C and wasm in the table, and the GPU subset has a route to GLSL, through IRs whose meaning is Bench's. Nothing keeps a JavaScript implementation on purpose; the only JavaScript left is a backend's output and, until the math leaf lands, the host's `Math` as a marked gap.

**Why it serves something other than the founding examples:** the cases that force the new IR come from Lens Bench and the PEG runner (stage 1's two non-founding ports): optics needs `inout` and f64 bit-exactness through a second backend; PEG needs recursive unions, maps, strings by code point and failure values. None of the founding Dialects' Kernels does.

## Options passed over

| Option | Why not now | When it would be right |
|---|---|---|
| **Grow kit/ir** to take Bench (integer types, tagged and recursive types, maps, sets, value lists, deep `==`, `inout`, failure, new traps) | two meanings on shared nodes (`index`, `eq`, `store`, list nodes, bitwise ops, string order) told apart by a flag that every consumer reads; dead JavaScript nodes (`undef`, `truthy`, entities, handles, totals) stay in Bench's path; and the work is deleted when the JavaScript path is | if the JavaScript DSL path were to stay indefinitely, so that one IR serving both forever beat two for a while |
| **Lower only Bench's GPU-able subset to today's kit/ir** (f32, vectors, structs, bounded lists, loops), and run the rest in the interpreter | the fastest route to a shader, but it leaves the CPU path in a tree-walker and gives C and wasm no route; and kit/ir still lacks integers, which a GPU subset needs | as a stopgap if a `gpu` slot in Bench is needed before Bench IR exists; the lambdas it takes are the ones Bench IR will later take |
| **Retarget kit/lower to Bench IR now**, so one IR serves both front ends at once | rewrites a 3,400-line lowering (CPU tier draft's figure) whose front end is slated for deletion | if the JavaScript path's deletion slipped far enough that two IRs cost more than the rewrite |
| **Emit backends straight from the checked tree**, no IR | each backend would desugar again: LoadHigh's interpreter re-derived types in 27 places (foundations §5) | never for a language meant for four backends |
| **Desugar Bench to JavaScript** and feed the existing lambda path | an escape hatch by construction, and JavaScript's reference semantics are not Bench's | never |
| **Bench's interpreter as the only runtime** until C or wasm | correct, but tree-walking is likely too slow for per-sample audio or per-frame steps in stage 2 (not measured) | if stage 2's shadow runs prove fast enough interpreted; then the JS emitter waits |

## Spec gaps found while mapping

Each is a spot where an implementer of the IR must guess. They belong to the spec leaf (`kit/bench/LANGUAGE.md`) or the design pass:

1. **Nested optionals.** "Any type may be optional", and generics make `T?` at `T = int?`; is that `int??` (two kinds of `none`) or flattened? A map of optionals' read has the same question.
2. **Map keys holding floats.** `==` follows IEEE (`nan != nan`, `-0 == 0`), so a `nan` key can never be read back; JavaScript's `Map` uses SameValueZero. Which does a map use?
3. **Pushing past `max`.** `[T max n]` "never holds more than n": does a push past it trap `capacity`, and what is the `max` of `<xs> + <ys>`?
4. **Shifts.** A count at or past the width, a negative count, and whether `>>` on a signed type is arithmetic.
5. **`**` on integers** with a negative exponent computed at run time: a trap, and which kind? And `abs` of the most negative `int`.
6. **`%` by zero on integers**: the guarantee lists only division.
7. **Vectors are f64 only**, so no Bench vector can reach a shader (R001). The foundations proposed `f32` or `f64` vectors; a `gpu` slot needs the `f32` ones.
8. **Mixed comparisons.** "Two types never mix" but "comparisons across types compare true values": the IR needs a compare across integer widths and floats, which the spec should state with an example.
9. **A memory budget.** The guarantee names steps and depth; value copies and growth have no `cells` budget, which the CPU tier has.

## Premises this corrects

- **The foundations §5.3:** "The checker emits the typed core IR … This is the kit's existing shape (`kit/ir`, …)." The shape holds (checker → typed IR → interpreter and backends), but the IR is a new one; kit/ir's meaning is JavaScript's.
- **The CPU tier draft's "lists are references" and its wasm arena per call** assumed JavaScript's semantics. Bench chose values, and foundations §6 chose reference counting with copy-on-write; the memory LIR should follow foundations.
- **The design's section 6, stage 1,** says lowering to the kit's IR is a spike inside the stage; this doc is that spike, and its answer is "not to kit/ir".
- **A name collision to fix:** kit/ir calls its default verifier profile "Bench" (a Kernel with no needs), from before Bench was a language. Rename it (the `bench` tier, or "the bounded profile") when Bench IR lands, so "Bench" means one thing.

## Proposed leaves for stage 1b

Rough sizes, in agent sessions; none is scheduled by this doc.

| # | Leaf | Size | Blocked by |
|---|---|---|---|
| 1 | **Design pass with Ben**: Bench IR's types (named table, integer widths, tagged unions, maps, sets, `Bytes`, `Char`), nodes, trap kinds, `needs`, the value encoding at kit/run's seam, the spec gaps above; a dated design doc, with the premise corrections made in place | 1 | spec, this spike |
| 2 | **Bench IR: types, verifier, printer, JSON form**, sharing `Span`, `Trap`, `Need`, `VecType` and `DEFAULT_BUDGET` with kit/ir by import | 1 | 1 |
| 3 | **Lowering, part 1**: scalars and integer ops, records, enums, unions, `match`, control flow, functions, monomorphization, lambda specialization (with the defunctionalization fallback), constants as values | 1 | 2, check-flow |
| 4 | **Lowering, part 2**: lists, maps, sets, strings and formatting calls, `inout`, failure and `try` | 1 | 3 |
| 5 | **Bench IR interpreter**, held to the checked-tree interpreter on the corpus and the three ports (a random-program generator, foundations §5, if it fits) | 1 | 4, interp |
| 6 | **JavaScript emitter from Bench IR**, bit for bit with the interpreter, traps and step counts included; measures the cost of overflow checks (foundations §10, question 3) | 1–2 | 5 |
| 7 | **kit/lir's second input**: Bench IR's GPU-able subset to the LIR, integer arithmetic in the LIR, refusals with codes; a fields sketch ported to Bench and held to the interpreter within the GLSL tolerance | 1 | 5; useful before stage 2's `gpu` slot type |

Seven leaves, about eight sessions, plus a review at the container's close. The math leaf (Bench's own `sin`, `exp`, `pow`) becomes due with leaf 7 or with C and wasm, and is also what makes two browsers agree. C, wasm and the memory LIR stay at stage 6 of the CPU tier draft (after stage 4), now on Bench IR: about L each for the memory LIR, the runtime library (reference counting, maps, strings, formatting) and each emitter.
