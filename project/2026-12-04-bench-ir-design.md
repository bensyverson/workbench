# Design: Bench IR, the core IR below the checker

*2026-12-04, session 47, leaf `QaHMQ3` (ir47). A design doc; nothing here is built. It implements the lowering spike's recommendation, which Ben ruled (leaf `2dW008`, then [*One Rust core*](2026-11-23-delivery-decisions.md)): Bench gets its own core IR, in Rust, and kit/ir retires. Inputs: [the lowering spike](2026-12-04-bench-lowering-spike.md) (its construct table is the inventory this design covers), [the Rust core plan](2026-12-04-rust-core-migration-plan.md), [the language foundations](2026-12-04-bench-language-foundations.md) §5, §6, §10 and §11, [kit/bench/LANGUAGE.md](../kit/bench/LANGUAGE.md), [crates/bench-check/README.md](../crates/bench-check/README.md), [crates/bench-math/README.md](../crates/bench-math/README.md), [kit/ir/README.md](../kit/ir/README.md) and [kit/ir/trap.js](../kit/ir/trap.js), and the bench-eval crate as it stood in leaf `nyE9h1`'s worktree today (unfinished, unreviewed, not on main; read only for its shapes: `Val`, `TrapKind`, `Budget`, how it counts steps). A claim that cites a file was read there; the rest is design.*

## The short version

- **Bench IR is a typed, structured tree of statements and expressions over numbered locals**, one per monomorphic function, with every type in one interned table where records, enums and unions are nominal and may be recursive. It holds no function values, no generics, no sugar and no JavaScript meaning. It lives only in memory: the whole pipeline runs inside the core, so it has a printer for people and goldens but no serialized form.
- **Lambdas disappear in lowering.** Each function that takes a function is copied per lambda it is given, the lambda lifted to a function whose captures are extra parameters. Where that would not end, or a function value is chosen at run time, the parameter is defunctionalized: a union of the lambdas that reach it and an `apply` switch.
- **One runtime crate, `bench-rt`, under both interpreters**: the value type, traps, budgets, the primitives (strings, lists, maps, sets, formatting, number operations with their traps and cell charges) and the two value encodings. bench-eval (the tree-walker over the checked tree) stays the reference; the IR interpreter is held to it, and because they share the primitives, a difference between them is a lowering bug.
- **Budgets and traps are part of the language, not of an interpreter.** Four proposed spec entries fix the units of steps, depth and cells, the trap names, integer `**`, and `f32` vectors, so every backend stops at the same place.
- **Bench values never cross the wasm boundary as Bench values.** The output frame carries host-shaped buffers (DOM patches, uniforms, audio, pixels); what is persisted (replay logs, checkpoints, storage, downloads) uses one canonical binary encoding with its schema in its header, and people and the CLI use one type-directed JSON form. The thin layer decodes neither.
- **Needs** are what a function asks of the target that runs it (`f64`, `heap`, `text`, `loop`, `recursion`, `trap`), summed through calls on the IR; a target (GPU, the real-time tier, the IDE) is the set of needs it grants.
- Of the spike's nine spec gaps, seven were settled when the spec was promoted; this pass settles the other two (`f32` vectors, the memory budget) and three it found (trap names, the units of steps and depth, integer `**`), as proposals in LANGUAGE.md.
- **No philosophical fork.** Two proposals are worth Ben's glance (the `vec2f` spelling, and that a `gpu` lambda must use wrapping arithmetic); both follow from rulings already made.

## Where the IR sits

```
source ─ bench-syntax ─▶ AST ─ bench-check ─▶ checked tree (AST + side tables)
                                                  │                    │
                                                  │ bench-eval         │ bench-ir lowering
                                                  ▼ (tree-walker)      ▼
                                           build-time values ──▶ Bench IR ──▶ IR interpreter (trace hook, debugger)
                                                                    │──▶ kit/lir's successor ─▶ GLSL ES 3.00   (bench-gpu)
                                                                    └──▶ memory LIR ─▶ wasm, C                 (later, if cpu-speed says)
```

Lowering reads the checked tree as bench-check's README describes it: the parser's arena and the side tables keyed by its ids (`ExprInfo { ty, res, short }`, `Res::Call(CallInfo)` with its target, positional arguments, type arguments and failure type, `Res::Lambda` with its captures, `PatInfo`, the locals per declaration). It does not re-derive a type or a resolution: everything it needs is in those tables (the foundations' lesson from LoadHigh, whose interpreter re-derived types in 27 places). What flow proved is trusted, not re-proved: a narrowed optional is opened with a node that the interpreter treats as a kit bug if it ever finds `none`.

**Lowering starts from entry points** (the functions a host calls: `wb bench run`'s function, later a package's `init`, `step` and view render) and makes the functions they reach, one copy per type arguments and lambda shape. Top-level constants are not lowered: an evaluator computes them once at build time (bench-eval today, `[lines.constants]`) and the IR holds them as values of any type.

## The type table

Every type a program uses is one entry in an interned table (`TypeId`), so equal types have equal ids and a record can name itself through a list. After lowering there are no type parameters, function types, aliases, `Never` or `Error`.

| Kind | Entry | Notes |
|---|---|---|
| integers | `Int(I32 \| U8 \| U16 \| I16 \| U32)` | width and signedness on the type; every operation names it |
| floats | `F64`, `F32` | an `F32` value is always already rounded |
| `bool` | `Bool` | |
| `Char` | `Char` | a Unicode scalar value (never a surrogate, at most U+10FFFF); a code point, not a byte |
| `String` | `Str` | valid Unicode always (`String(units:)` and `String(utf8:)` give `none` otherwise), so UTF-8 inside the core |
| `Bytes` | `Bytes` | its own kind, packed, because its representation differs; it takes the list operations as `[u8]` does (`[decide.bytes-lists]`) |
| vectors | `Vec { n: 2..=4, of: F64 \| F32 }` | `F32` per the proposed `[decide.vectors-f32]` |
| lists | `List { elem, max: Option<u32> }` | the max is part of the type; see "Lists with a max" |
| maps, sets | `Map { key, val }`, `Set { elem }` | insertion-ordered; keys compare as SameValueZero (`[decide.equality-keys]`) |
| tuples | `Tuple([TypeId])` | |
| optionals | `Opt(TypeId)` | never of an `Opt` (`[decide.no-nested-optional]`; the verifier refuses one) |
| records | `Record { decl, name, fields: [(name, TypeId)] }` | nominal by the source declaration; fields in declaration order |
| enums | `Enum { decl, name, members }` | a member is its index |
| unions | `Union { decl, name, cases: [(name, [(name, TypeId)])] }` | tagged; a case is its index; may contain itself through any path (`[values.recursive-types]`) |
| closure unions | `Closures { site, cases }` | made only by the defunctionalization fallback (below); a union whose cases are lambdas and their captures |
| unit | `Unit` | only as a function's result |

**Choices.**

- *Integer widths as types, every operation typed* (chosen), against one 64-bit integer with the type on the side (as bench-eval's `Val::Int(i64)` holds them at run time). An IR node says `add.u8`, so a backend never has to look up what a value's width is, the verifier can check it, and GLSL and C pick their instruction from the node. A run-time value may still be an `i64`; the IR does not care. The other would be right only if the IR were never emitted.
- *Nominal, interned, recursive by id* (chosen), against kit/ir's structural inline types, which cannot name themselves (the spike's table). The table entry keeps the source declaration and the names, because the value encoding and the printer need them; the identity is the entry.
- *Optionals as their own kind with explicit nodes* (chosen), against representing `none` as a sentinel in the value. The interpreter is free to store a present optional as its plain value (no nesting makes that unambiguous, as bench-eval does), but GLSL and C need a `{ has, value }` struct, so the IR says where a value is wrapped and opened.

### Lists with a max

`[T max n]` fits where `[T]` or `[T max m]` (`m >= n`) is expected (`[decide.capacity]`). In the IR that move is an explicit `Retype` node, free at run time, so every node's type is exact and a GLSL backend sees the one place a fixed array would have to become growable (and refuses it). A capacity check happens where a list grows in a place of a bounded type: `push`, and `+` (whose result has the max of its left side), trapping `capacity`.

## The nodes

> **As built (bench-ir, session 48, C78yWx; crates/bench-ir/README.md is the reference):** every loop statement carries a label, not only `Loop`, since `break` and `continue` need a target in each. `Make`, `MakeCase`, `Member` and `Convert` drop the type fields that the node's own type and its operand's already carry. A `TryCall`'s `ok` local stays in scope after the statement when `on_fail` diverges (ends in `Return`, `Fail`, `Break` or `Continue`), and only inside `on_ok` otherwise: this is how `try <call>` keeps its value, and lowering follows it. Nominal types are one table entry per declaration and type arguments, so lowering keeps the map from (declaration, type arguments) to the entry. A map entry's `default:` is a hoisted local; Ben ruled it lazy (session 49, `[decide.map-default-lazy]`), so lowering computes that local as `select(isnone(get(m, k)), <default>, unwrap(get(m, k)))`, or in an `If` when the default needs statements, and a plain store with no default binds a placeholder. (First built that way in session 49, leaf CZiQIA; this note originally said the default was evaluated eagerly, which the ruling replaced.) Function needs and the checked/proven flag on trapping operations come with ir-lower-b.


> **Correction (session 50, leaf EDPHB7; crates/bench-ir/README.md is the reference):** the `While` row below said `While(cond, body)`. It is `While { label, test, cond, body }`: `test` is a block (usually empty) of the statements a `while`'s test needs (`while try t(n)`, `while a && try b()`), run each pass before `cond` is evaluated in its scope; `body` still sees the test block's locals, and `continue` goes back to `test`. A false `cond` leaves the loop and charges nothing; a true one charges a step in a counted function, then runs `body`. That is bench-eval's rule (the pass is charged after the test), and it replaces "each pass charges a step as it begins" for `While`; `ForRange` and `ForEach` still charge as a pass begins. Lowering no longer turns a `while` with a hoisted test into a counted `Loop`. The verifier checks the test block, the condition and the body in that scope order (V202, V601).


> **Additions to the node tables (session 50, leaves juC0fG, 6isLJ8, RCBpE1, TWAjTy; crates/bench-ir/README.md is the reference):** (1) `Declare(local)` is a statement: a local with no value yet, which every path must `Set` whole before anything reads it (verifier V205); lowering uses it for the result of an `if` or `match` whose arms need statements, replacing the placeholder value bound first, so a type with no placeholder lowers. (2) `KeyMissing { place, key }` is an expression: true when the map the place names holds no `key` or the path to it cannot be followed; it never traps. It is the test behind a map's lazy `default:`, which is a key expression of a place and so runs before the path is bounds-checked. (3) `Step::Unwrap` is a place step into the payload of an optional flow proved present. (4) `Program::consts` now holds each constant's value, as bench-eval computed it once (`Program::constant_value`); a use is `Const(id)` and charges nothing, where the first lowering inlined the constant's expression at each use. (5) A float `**` is `Prim("pow")`. The rows below that say otherwise are corrected by this note.

A **Program** is the type table, the constants (each a typed value), the functions, the entry points (source name to function) and the file table its spans refer to. A **function** has a display name (the source name, its type arguments and, for a specialization, the lambda it was made for: `map<f64, int>[lambda at optics.bench:41:12]`), its parameters (each a local, a type and a mode, `value` or `inout`), its result type, its failure type if it fails, its locals (typed, named, with the span of their declaration), a body, its needs, and **`counted`**: whether entering it charges a step and a depth level (true for your functions and lifted lambdas, false for core-library bodies and the helpers lowering makes; see "Budgets").

Every node has a span (`FileId` and a byte range in that file's UTF-8 text, mapped to UTF-16 only at the boundary, as everything in the core is). Every expression has a type.

### Statements

| Statement | Means |
|---|---|
| `Let(local, expr)` | binds a local, block-scoped |
| `Set(place, expr)` | stores into a place (`[decide.assign-order]`: the place's indexes and keys are already locals, see Places) |
| `Change(place, op, args, dst?)` | a changing core operation on a place: `push`, `removeFirst`, `removeLast`, `truncate`, `swapAt`, `insert`, `remove` (a map entry made by `default:` is a place, not an operation); `dst` takes `removeFirst`'s item. Arguments are evaluated before the place changes (`[decide.changing-call-reads]`) |
| `Eval(expr)` | a call whose value is dropped |
| `If(cond, then, else)` | |
| `Switch(on, arms, default?)` | on a union or enum tag, an integer, a `Char` or a string; a union arm binds the case's fields to locals, so a case's fields are read nowhere else |
| `ForRange(counter, start, end, body)`, `ForEach(binding, source, body)`, `While(cond, body)` | the three source loops, kept structured because GLSL and C want them so; the source is evaluated once (`[settle.for]`); each pass charges a step in a counted function |
| `Loop(label, body)`, `Break(label)`, `Continue(label)` | |
| `Return(expr?)`, `Fail(expr)` | `Fail` ends the function in its failure |
| `TryCall { call, ok: local?, on_ok, err: local, on_fail }` | **the only place a failing call stands.** `try <call>` is `on_fail = [Fail(err)]` and an empty `on_ok`; `match <call> { .ok(v) => … .failed(e) => … }` fills both blocks |

### Expressions

| Expression | Means |
|---|---|
| `Lit(value)`, `Const(id)` | a literal of any type (a scalar, a string, or a whole value lowering or build time made) |
| `Local(id)`, `Read(place)` | a local, or a path through it |
| `Int(op, IntTy, a, b?)` | `add sub mul neg div rem pow abs` (trapping `overflow`, `division-by-zero`, `negative-exponent`), `addw subw mulw` (wrapping), `adds subs` (saturating), `and or xor not shl shr` (`[decide.shift]`, `[settle.int-edges]`) |
| `Float(op, FloatTy, a, b?)` | `add sub mul div rem neg`; IEEE, never fused (`[settle.float-edges]`) |
| `Vector(op, VecTy, …)` | componentwise `add sub mul div neg`, scalar `mul div`, `dot length normalize mix cross`, in exactly the order `[vec.order]` writes |
| `Cmp(op, a, b)` | one type; see "Comparisons" |
| `CmpNum(op, a, b)` | two numeric types (`[settle.compare-example]`) |
| `Eq(a, b)`, `Ne(a, b)` | deep `==` on any type, IEEE inside (`[num.ieee]`) |
| `And(a, b)`, `Or(a, b)`, `Not(a)`, `Select(c, a, b)` | lazy; `Select` is an `if` expression whose arms are expressions (arms with statements are lowered to an `If` that sets a local) |
| `Convert(kind, from, to, a)` | `widen` (exact), `checked` (traps `conversion`), `round` (to `f32`), `exact-float` (`f32` to `f64`) |
| `Wrap(a)`, `None(ty)`, `IsNone(a)`, `Unwrap(a)` | optionals; `Unwrap` is opened by flow's proof (above) |
| `Make(ty, fields)`, `MakeCase(ty, case, fields)`, `Member(ty, index)`, `MakeTuple`, `MakeVec`, `MakeList`, `MakeMap`, `MakeSet` | values; fields in declaration order (written order is already spent: lowering evaluates labeled arguments left to right into locals first, `[lines.eval-order]`) |
| `Field(a, i)`, `Item(a, i)`, `Comp(a, i)`, `Index(a, i)` | record field, tuple item, vector component, list or vector index (trapping `index`) |
| `IsCase(a, case)` | `<u> is .<a>` |
| `Retype(a, ty)` | a list into a wider max (above) |
| `Call(func, args)` | a call that cannot fail; an argument is a value or, for an `inout` parameter, a place |
| `Prim(op, args)` | a core primitive (below) |

**A failing call is never inside an expression.** Lowering hoists it into a `TryCall` ahead of the expression, in evaluation order, as kit/ir hoisted statements out of expressions. So an expression has no early exit except a trap, a backend can evaluate it as one unit, and failure is one node a backend implements once (a C backend: a flag and an out-parameter; GLSL: refused).

**Places.** A place is a local and a path: field, tuple item, vector component, list index, map entry with its default. Lowering puts each index and key in a local before the value is evaluated, so the order `[decide.assign-order]` fixes (place, then value, then check and store) is visible in the IR and every backend inherits it. An `inout` argument is a place.

### The core: primitives and bodies

The core table in bench-check declares about 150 signatures. In the IR they split in two:

- **Primitives** (`Prim`): what needs a runtime or must be one routine everywhere: string functions, `chars`, `units`, `utf8`, `String(units:)`, `Char(<n>)`, parsing, formatting (shortest round trip, `:.n`, `:,`), list reads (`count`, `get`, `first`, `slice`, `contains`, `indexOf`, `reversed`, `join`, `min`, `max`, `startsWith`, `+`), map and set reads, the math functions (bench-math), `roundHalf*`, `sign`. Each primitive has a typed signature, a trap list and a cell charge in one table in bench-rt, which both interpreters call.
- **Bodies in Bench**: the higher-order functions (`map`, `filter`, `flatMap`, `reduce`, `any`, `all`, `find`, `findIndex`, `sorted`, `List`, `unwrap`). Lowered from Bench source like your code, they are specialized per lambda like your code, and `sorted` is the merge sort `[decide.sort]` describes, written once.

*Bodies in Bench* (chosen), against (a) higher-order primitives that take a function value, which would put function values back into the IR and in front of GLSL and C, and (b) generating their IR from Rust code in lowering, which works but is harder to read and to check than ten short Bench functions. The cost: the core's higher-order functions accept a failing lambda and then fail with it (`[decide.failing-lambdas]`), which your own Bench cannot say. The specializer handles it: when the lambda a body is specialized for fails with `E`, each call of it becomes a `TryCall` that passes `E` up, and the copy fails with `E`. The bodies are checked by bench-check as an ordinary file (their parameter types do not fail, so they check), with a test that each body's signature equals its core-table entry. **When the other would be right:** if a body's specialized IR measured slower than a primitive would be (the cpu-speed spike), a primitive with a known lambda (after specialization, a direct call) can replace it without bringing back function values.

### Comparisons

> **Corrected 2026-12-08:** `CmpNum` is retired. Ben ruled on 2026-12-05 that no comparison crosses number types without an explicit conversion (LANGUAGE.md `[num.compare-types]`), so the checker refuses `-1 < <u32>` and `<f64> == <f32>` (A008, with an edit that converts one side), and every `Cmp` takes one type. The table row above and item 8 below describe the design as it was.

Every Bench number is exactly an `f64`: an integer of at most 32 bits is, and an `f32` widens exactly. So `CmpNum` (`-1 < <u32>`, `<f64> == <f32>`) is "widen both to `f64` and compare", exact by construction, and `nan` compares false as IEEE says. `Cmp` on strings orders by code point (`[str.order]`), which on UTF-8 is byte order: no decoding needed. `Eq` is deep and IEEE at the leaves (`[nan] == [nan]` is false); map keys, sets, `contains` and `indexOf` use SameValueZero (`nan` equals `nan`, `-0` equals `0`), which is the primitives' business, not a node.

## Traps

**One definition, in bench-rt, imported by every engine:** `TrapKind` (the nine names the proposed `[decide.trap-names]` lists: `index`, `overflow`, `division-by-zero`, `conversion`, `capacity`, `negative-exponent`, `steps`, `depth`, `cells`), and `Trap { kind, file, span, function }`, where `function` is the source function's display name and the line is computed from the span when shown. kit/ir's `{ kind, span, kernel, line }` carries over as this shape; its message forms (`the step budget (500) ran out in p.breaks at line 3`) carry over as `TrapKind::message`.

| Kind | Raised by |
|---|---|
| `index` | `Index`, `removeFirst`/`removeLast` on an empty list, a `Set`/`Change` through an index out of range |
| `overflow` | `Int` `add sub mul neg abs pow`, `div` and `rem` of the type's lowest value by `-1`, unary `-` of a non-zero unsigned (`[settle.int-edges]`, `[decide.int-pow]`) |
| `division-by-zero` | `Int` `div` and `rem` by zero |
| `conversion` | `Convert(checked)`: not whole, or out of range |
| `capacity` | growing a bounded list past its max (`push`, `+`) |
| `negative-exponent` | `Int` `pow` with a negative exponent |
| `steps`, `depth`, `cells` | the budgets |

**What a trap's span is.** Parity between engines includes the span, so it is fixed here: the source expression whose operation stopped (the binary expression, the index, the conversion call, the `push` call, the compound assignment); for `steps` and `depth` on a call, the call; for `steps` on a loop pass, the loop statement; for `cells`, the expression that made the value. A node lowering makes carries the span of the source node it implements. **Inside a core body, the span is the user's call of the core function**, never a line of the core's source: the core is opaque, as a primitive is.

**No `unsupported` kind.** bench-eval's work in progress has a `TrapKind::Unsupported` for forms it does not run yet. That is not a trap the language knows (`[decide.trap-names]`: a stop that is none of the nine is a kit bug), so it belongs in `RunError` as an internal error, and an engine that meets an impossible state (an `Unwrap` of `none`, a `Switch` with no matching arm) reports that, and never panics.

**What retires from kit/ir:** the `kernel` field (a function's display name now), `TRAP_SOURCE` (no emitted JavaScript embeds a trap), and the CPU tier's string-compare step charge (strings compare in bench-rt; see "Budgets", known looseness).

## Budgets

The proposed `[decide.budgets]` makes the budgets' units part of the language, because "the same answer everywhere" has to include where a run stops. In the IR they are carried by two facts, not by nodes:

- **A counted function** charges one step and one depth level on entry, after its arguments (defaults included) are evaluated. Your functions and lifted lambdas are counted; core bodies, `apply` dispatchers and lowering's helpers are not. So a lambda `map` calls is charged, and `map`'s own loop is not.
- **A loop pass** in a counted function charges a step as it begins. A loop inside a core body charges nothing. (Corrected, session 50: a `While` charges after its test is true, as bench-eval does; see the note under "The nodes".)

Cells are charged by the primitive or constructor that makes a value, from bench-rt's table, by the rule in `[decide.budgets]` (what a value gains; literals, copies and assignment free). An optimization that removes or moves a node must keep its charges; the verifier cannot see that, so parity tests do.

**Core bodies charge cells with `charge(n)` (session 51, leaf b8GYEY).** A core function written in Bench (`core_bodies.bench`) stands for a bench-rt function, and its counts must be that function's, including at a trap. bench-rt charges a batch at one moment (`map`, `filter`, `flatMap` once at the end with the result's length; `List`, `sorted` and the `Bytes` forms up front; a string function the result's cells after it ran), and a trap reports the total the charge would have reached. So per-push charging in a body would report a smaller total at a trap than bench-eval. The rule: a push in an uncounted function (`Function::core`) charges no cells, and the body calls `charge(n)` at the point bench-rt does, and `reserve(n)` where bench-rt checks the budget before it builds a batch (`flatMap`). Both are primitives (`Prim` nodes named `charge` and `reserve`, no body) that the interpreter and any backend implement with the meter; no engine tests a function's name. A core body with a cell cost that is not a push (a string it makes, a map key it adds) must `charge` it too, since only pushes are exempt. **`hold` and `settle` (session 51, vYsBiJ; replaced `prepay(n)` in leaf 9fVUHl):** the new map keys one place walk adds are charged together once the place is walked (`[decide.budgets]`): lowering brackets the stores that may add them with `hold` and `settle`; between them an engine counts the keys the stores really add (an inner key an outer default already holds is not added, which `prepay`'s count taken before the stores got wrong) and `settle` charges the count at once. A backend implements them with the meter and a held counter that resets per run. Counts at success and at every cut budget are held by the agree and parity tests (`tests/lower_hof_rest.rs`, `tests/interp_corpus.rs`).

*Implicit by node and function* (chosen), against explicit `Tick` and `Charge` statements that lowering places. Explicit charges would let a later pass merge them (one charge of `n` before a straight loop), which a compiled backend may want; until one does, a flag on the function and the loop nodes is less to verify. **Exports** (C, a plugin) run with no budgets at all: the foundations (§11) keep budgets in the IDE, so an exported program that would have run out of steps runs long instead. Every engine the IDE runs (both interpreters, a generated wasm module if one comes) counts exactly.

**Known looseness, kept on purpose:** a step bounds passes and calls, not work inside a primitive (comparing two long strings, `join`, `sorted`'s merges are uncharged), as kit/ir's steps did not bound work inside a host call either. The cells budget bounds how big those inputs can grow, so the work per step is bounded too. If a workbench shows a hang inside one primitive, charging by size (kit/ir's string compare did, per 256 units) is the fix; it would be a spec change.

**A difference to settle in bench-eval** (leaf `nyE9h1`, in progress): today it charges a step before evaluating a callee's defaults, and charges a step for a core function called through a function value. Both differ from the proposed rule; the leaf that moves it onto bench-rt (below) conforms it.

## Needs

**A need is something a function asks of the target that runs it**, recorded with the span of its first cause and, when it comes from a callee, `via` that callee, and summed through calls (kit/ir's `Need { need, span, via }` shape and summing carry over; its `fnref` need does not, since no function values remain).

| Need | Recorded for |
|---|---|
| `f64` | any `f64` value or `vec2`..`vec4` |
| `heap` | an unbounded list, `Bytes`, a map, a set, a recursive type, a recursive closure union |
| `text` | `String` (a `Char` alone is a `u32` and needs nothing) |
| `loop` | a `while` |
| `recursion` | a cycle in the call graph |
| `trap` | an operation that can trap and is not proven not to (each node carries `checked` or `proven`; lowering writes `checked`, and a later range pass may prove some) |

A **target** is the set of needs it grants:

| Target | Grants |
|---|---|
| the IDE's engines (both interpreters; generated wasm later) | all |
| C export | all, budgets off |
| the real-time tier (an audio plugin's process call, foundations §11) | `f64`, `trap` (the platform outputs silence and reports); not `heap`, `text`, `loop`, `recursion` |
| GPU (`gpu (<P>) -> <R>`, design §2.8 rule 7) | none of them |

**Why `f64` and `trap` are needs now** (the spike said no new need was required and left both to the GPU lowering): the design's rule 7 has the checker refuse a lambda for a `gpu` slot from the summed needs, before lowering. A callee three calls down that uses an `f64` or an `int` `+` is invisible to a type check of the lambda alone. **One computation, not two:** the `gpu` slot check lowers the lambda (lowering is cheap and already run on each build) and reports the IR's needs, with their spans and `via`, as checker diagnostics. The checker does not keep a second needs pass.

**The GPU and traps.** Ben's ruling on the GPU's guarantee (foundations, call 3: agree within a tolerance, or be refused) means an operation that traps on the CPU and silently wraps or clamps on the GPU cannot be allowed. So a `gpu` lambda uses the wrapping operators (`+%`, `*%`) and indexes it can prove in range, and the refusal's fix-it offers the wrapping operator. The proof that matters first is kit/ir's own (its "Loop-index reads"): `<xs>[<i>]` inside `for <i> in 0 ..< <xs>.count`, or with `<xs>` of `max n` and `<i>` counting to `n`. That proof pass is bench-gpu's work (leaf `4Czla0`), not this design's.

## Lambdas: specialization and its fallback

After checking, a function value in Bench is a lambda, a named function or a core function, passed as an argument or kept in a local `let` (`[fn.lambda]`), never stored or returned (`A032`). Lambdas capture by copy at creation and never assign what they capture (`[decide.capture]`, `A042`).

**Specialization.** Lowering lifts each lambda to a function whose parameters are its captures, then its own parameters. A function that takes a function parameter is copied per **shape** of what it is given: the lifted function, and recursively the shapes of any function values among its captures. Inside the copy, a call of the parameter is a direct `Call` of the lifted function, with the captured values passed from extra parameters the copy gains. A local `let <f> = <lambda>` stores its captures in fresh locals at that line, so a later change to a captured variable does not reach the lambda (`[decide.capture]`). Passing a parameter on (`h(<g>)` inside `f`) carries the shape on, so `f$L` calls `h$L`. Named functions are lambdas with no captures; core functions passed by name (`<xs>.map(abs)`) become a direct `Prim` or body call. Specialization is demand-driven from the entry points, keyed by (function, type arguments, shapes), so each copy is made once.

**When it would not end, defunctionalize.** A recursive function that passes itself a new lambda each level (`fn f(g, n) { … f((x) => g(x) + 1, n - 1) }`) makes shapes that nest without end. Lowering detects it as the checker detects polymorphic recursion (`[decide.polymorphic-recursion]`, `src/recur.rs`): a shape that contains itself along a cycle of copies. Then that parameter, and only that one, gets a **closure union**: one case per lambda site that can reach it (finite: sites are in the source), each case holding that lambda's captures; making a lambda is `MakeCase`, and calling the parameter calls an `apply` function that switches on the case and calls the lifted lambda. A function value chosen at run time (`let <g> = if <c> { <f1> } else { <f2> }`, if the checker allows it) takes the same path: two cases, no recursion.

- **Needs follow from the union's shape.** In the recursive case the union contains itself (a captured `g` of the same union), so it is `heap` and never reaches a GPU. A non-recursive closure union is a small tagged struct: GPU-able.
- **Budgets follow from the rule.** `apply` is not counted; the lambda's lifted function is. So a call costs the same step and depth level whichever path lowering took, and the two paths agree with bench-eval.

*Specialize first, defunctionalize only what cannot be specialized* (chosen; the spike proposed it), against defunctionalizing everything (simpler lowering, one `apply` switch per call of a function value; it costs a switch per call and makes every function value a GPU-hostile union unless optimized away) and against closures (function values at run time, which no backend but the interpreter wants and GLSL cannot have). **When the other would be right:** if the number of copies grows large in real packages (code size in a generated wasm or C build), defunctionalizing parameters whose functions are called rarely trades speed for size; it is a lowering switch, not an IR change.

## Copy-on-write

Bench's semantics are values (`[values.copy]`): every assignment copies, and "a copy costs nothing until one of the two is changed". **The IR states the semantics, not the mechanism.** It has no references, no counts and no copy nodes: a `Set` or `Change` on a place changes that place's value and no other. Each engine supplies the mechanism:

| Engine | Copy-on-write by |
|---|---|
| both interpreters (bench-rt's `Value`) | `Rc` per heap value and `Rc::make_mut` down the place's path: a value held once is changed in place, a shared one is copied at the first level that is shared |
| GLSL | none needed: it has no heap types, and its structs and arrays copy on assignment, which is Bench's rule |
| C and generated wasm (later) | reference counting made explicit in the memory LIR, with reuse when a count is one (Perceus, foundations §6); no cycles are possible, because values are acyclic |

**Why it works without a collector:** values cannot contain themselves (no references; lambdas cannot assign what they capture; closure unions hold captured copies), so counts free everything (foundations §6).

**The trap that makes it slow.** In an `Rc` engine, a read that clones a list's `Rc` before a write to the same place (to take its `count`, say) makes the write copy the whole list, and a loop that does it each pass turns O(n) into O(n²). Engines read through borrows, and a test builds a 100,000-item list by `push` in a loop and asserts it takes linear time (the test is cheap; the bug is silent otherwise).

**Later, an ownership pass.** A local's last use can move its value instead of sharing it (`let <ys> = <xs>` followed by a change to `<ys>`, with `<xs>` dead, need not copy). That is an analysis result, a `last use` mark on `Local` reads, that changes no meaning: an engine may ignore it. It waits for the cpu-speed spike to show copies costing time.

## Values at the boundary, in logs and in hashes

The leaf asked for the value encoding at kit/run's seam to become the encoding of values in the output frame and in replay logs. Reading the Rust plan's boundary closely, **Bench values do not cross the boundary as Bench values at all**:

- **Out**, the frame carries DOM patches (strings the core already formatted), diagnostics, GPU jobs (uniforms as typed arrays laid out by the GLSL emitter's uniform table), pixel buffers (RGBA8), audio buffers (`f32`), and host requests. A view is Bench returning typed nodes, which the core diffs into patches (Ben's ruling); a value shown to a person is formatted by the core. Nothing in `web/` ever needs to know what a Bench record looks like.
- **In**, events come in host shapes `wb-abi` defines (key, pointer with a node id, wheel, MIDI bytes, timer, a view's gesture with its typed payload). The core makes the Bench value of the port's declared type from them; there is no generic "JavaScript value to Bench value" conversion.
- **Persisted** values do cross, as bytes the thin layer stores or downloads without reading: replay logs, checkpoints, saved state. So the encodings below serve storage, hashing and people, and the frame carries them as opaque bytes.

This is a premise correction to the leaf's description and to the spike's "the seam that is real" paragraph: the seam is persistence, not the frame. (The JS kit needed a JS-facing encoding because JavaScript views read state; Bench views do not.)

**One definition, in bench-rt, of two encodings**, both from the type table, round-trip tested against each other:

1. **The canonical binary form**, for replay logs, checkpoints, storage and **state hashes** (sha256 over these bytes; wb-run's leaf `DlGHRP` names this design as the source of its hash). A header carries a version and the schema of the value's type (the type-table entries it reaches: kinds, names, fields, cases, members), so a log can be read without the program that wrote it (the CLI, a log viewer, a kit upgrade's migration). Then the payload, with no per-value tags: integers little-endian at their width, floats as their bits, `bool` one byte, `Char` four bytes, strings and `Bytes` a LEB128 byte length and the bytes, lists, maps and sets a length and their items in order (map entries in insertion order, since iteration order is observable), records and tuples their fields in order, a union case or enum member its index, an optional a byte and maybe the value. Canonical means one encoding per value: **every NaN is written as the one quiet NaN** (wasm does not fix NaN bits, and no Bench program can observe them: there is no bit-level read of a float), and `-0` keeps its sign (`1 / <x>` observes it).
2. **The JSON form**, type-directed both ways, for `wb bench run`'s arguments and results, scripted inputs, goldens, the agent's snippets and people: integers as JSON integers; floats as the shortest decimal that reads back (an `f32` as the shortest that reads back as that `f32`), `-0` as `-0`, and `"nan"`, `"inf"`, `"-inf"` as strings; `Char` a one-character string; lists, tuples, vectors, sets and `Bytes` arrays; maps arrays of `[key, value]` pairs (keys may be records); records objects in field order; an enum member its name; a union case `{ "<case>": { <fields> } }`, or `"<case>"` with no fields; an optional `null` or its value, **unambiguous because optionals never nest** (`[decide.no-nested-optional]` pays off here). Reading is strict and reports a path (`$.rays[3].dir: expected f64, got "x"`).

*Schema in the header* (chosen), against a type-directed payload with no schema (smaller by the header; unreadable without the exact program, and a log outlives an edit) and against tags per value (self-describing at every level, as CBOR is; a list of a million `f64`s grows by an eighth, and the schema is the same for every item anyway). *JSON type-directed* (chosen), against tagged JSON (`{"$record": "Ray", …}`): agents and people write these arguments, and the type is always known where they are read.

**bench-eval's `json.rs`** is a stub in the work in progress, and `wb bench run <file> <fn> [<json args>]` is in that leaf's scope. If it lands a different mapping, the bench-rt leaf moves it to this one; the interp leaf should be told now (see the report).

## The two interpreters, and parity

**bench-eval runs on the checked tree, and stays the reference.** It is being built now, it is what the first page slice and build time use, and it needs no lowering, so it is the oracle lowering is held to. The IR interpreter runs on the IR, for three reasons the tree-walker cannot serve: it is what the GPU path is compared against within tolerance (the same program the GLSL came from, rather than its source), it is where the debugger's per-node trace hook lives (spans map back to source), and it is the baseline the cpu-speed spike times before deciding whether to generate wasm.

**They share bench-rt**: the value type, the traps, the budget counters, every primitive with its traps and cell charges, and the encodings. So a value, a trap and a count from either engine are the same Rust values, compared with `==`, and **a difference between them is a lowering bug** (monomorphization, specialization, places, failure, `inout`, the core bodies) or a bug in one engine's control flow. Two independent implementations of `split` would test `split` twice for no gain; the spec's own per-rule tests test the primitives once.

*Share the runtime* (chosen), against two fully independent interpreters (more independence, twice the primitives to keep identical, and every difference is first a hunt for which side's `split` is wrong) and against retiring bench-eval now and running everything through the IR (one engine, but then nothing checks lowering: the foundations' "the reference interpreter is the spec" needs a reference that lowering did not touch).

**How parity is tested.** An `Engine` trait in bench-rt (call an entry with arguments and a budget; get the outcome or the trap, and the step, depth and cell counts), implemented by both, and a test runner that runs a case through both and compares outcome, trap (kind, file, span) and counts exactly:

- every run-time rule test bench-eval has, made engine-generic;
- the three ports (leaf `u4I3xT`: optics bit for bit on 1,000 rays, the PEG runner, the calculator) and the corpus files that check;
- a seeded random-program generator of checked programs (foundations §5: Bench has no undefined behavior, so generated programs compare directly), including programs that exhaust each budget, so step, depth and cell counts are held as well as values;
- `wb bench run --engine tree|ir`, so a person can see a difference.

A difference is settled by LANGUAGE.md; where the spec is silent, bench-eval's behavior wins and the spec gets a `[decide.…]` entry, as for any ruling.

**Later, one engine in the product.** Shipping two interpreters in the wasm costs size against the 1 MB budget. Once the IR interpreter has held parity through the GPU leaf, the product can run only it (build time included, by lowering constants' functions as entries) and bench-eval can move to a test-only dependency. That is a decision for then, on measured size and the cost of lowering on each edit; this design does not make it.

## The nine spec gaps

The spike listed nine places an implementer of the IR would guess. Seven were settled when the spec was promoted, before this pass; two were left for it; and mapping the IR found three more.

| # | Gap | Where it stands |
|---|---|---|
| 1 | Nested optionals | settled: `[decide.no-nested-optional]` refuses every form that would nest. The IR's `Opt` never nests, the verifier refuses one, and the JSON form's `null` is unambiguous because of it |
| 2 | Map keys holding floats | settled: `[decide.equality-keys]`, SameValueZero for keys, sets, `contains`, `indexOf`; `==` stays IEEE. bench-rt canonicalizes `-0` to `0` and NaN to one NaN when hashing a key |
| 3 | Pushing past `max`; the max of `<xs> + <ys>` | settled: `[decide.capacity]` (traps `capacity`; the left side's max) |
| 4 | Shifts | settled: `[decide.shift]` (the count masked to the width, never a trap) and `[settle.int-edges]` (`>>` arithmetic on signed, zero-filling on unsigned) |
| 5 | Integer `**` with a negative exponent; `abs` of the lowest `int` | settled: `[decide.neg-exponent]` (traps `negative-exponent`; a literal one refused) and `[settle.int-edges]` (`abs`, `/ -1` and unsigned `-` trap `overflow`). **New here:** `[decide.int-pow]` proposes that `**` traps exactly when the exact power does not fit and `0 ** 0` is 1, so square-and-multiply and repeated multiplication agree |
| 6 | `%` by zero on integers | settled: `[settle.int-edges]` (traps as division does) |
| 7 | Vectors are `f64` only, so no vector reaches a GPU | **resolved here:** `[decide.vectors-f32]` proposes `vec2f`, `vec3f`, `vec4f` (below) |
| 8 | Mixed comparisons | settled: `[settle.compare-example]` (exact values across every numeric pair); the IR's `CmpNum` widens both to `f64`, exact for every Bench number |
| 9 | A memory budget | **resolved here:** `[decide.budgets]` proposes the units of all three budgets, cells included |
| + | Trap names: the leaf says `divide` and `convert`, the bench-eval work in progress says `division-by-zero` and `conversion`, and the spec names only two | **resolved here:** `[decide.trap-names]` proposes the nine, in bench-eval's spelling |
| + | When a step and a depth level are charged (before or after defaults; whether a core function or a lambda it calls counts) | **resolved here:** in `[decide.budgets]` |

**`[decide.vectors-f32]`, the options.** (a) `vec2f`, `vec3f`, `vec4f`, with every vector rule restated for `f32` (proposed): WGSL's own short spelling, which a later WGSL backend will print anyway; one name per type, as `vec2` is. (b) `vec2<f32>` with `vec2` meaning `vec2<f64>`: reads like `Set<T>`, but gives `vec2` two spellings and Bench no type arguments on anything else built in but collections. (c) No `f32` vectors; a `gpu` lambda's `f64` computed as `f32` on the GPU and compared within tolerance: no new names, but the CPU reference then computes something other than the shader at every step, and for an iterated map (a fractal, a simulation) "within tolerance" stops holding. The spelling is a taste call Ben may want to make; the need for `f32` vectors is not.

**`[decide.budgets]`, why these units.** Steps and depth as the bench-eval work in progress counts them (a pass or a call), pinned where it was loose. Cells as kit/ir counted them (items made, never decremented), widened to every collection and to strings, by what a value gains, because what a value gains does not depend on how an engine shares memory: physical copies (copy-on-write materializing) differ between engines and with optimization, so they cannot be what a deterministic budget counts. The alternative of a live-memory bound (what is held now) is what "memory" suggests, but it needs every engine to agree on when a value dies, which reference counting in the interpreter and a future ownership pass would not.

**These entries were proposals.** At integration (session 47) the main thread accepted `[decide.int-pow]`, `[decide.trap-names]` and `[decide.budgets]`; Ben then chose the spelling `vec2f`, `vec3f`, `vec4f` for `[decide.vectors-f32]` (same day). Accepted, they need tests: bench-check's `tests/coverage.rs` reads every id and now fails until each has an `ok!`/`bad!` pair or an `EXEMPT` line (see the report: this design could not touch crates/).

## Premises this corrects

These belong as marked corrections in their own docs; this pass could edit only this doc and LANGUAGE.md, so the integrator carries them:

- **The lowering spike, "What kit/ir already gets right"**: `Span`, `Trap`, `Need` and `DEFAULT_BUDGET` "carry over by import" was written for a JavaScript IR. In Rust they carry over as designs (the Rust plan already says so): `Trap` and the budget in bench-rt, `Need` in bench-ir.
- **The spike, "How the kit already marks those needs"**: "No new need kind is required … a trap is not a need either." Two are added, `f64` and `trap`, because design §2.8 rule 7 refuses a `gpu` lambda from summed needs before lowering.
- **The spike, "The seam that is real", and leaf `QaHMQ3`'s description**: the shared value encoding is for persistence and hashing, not for the output frame (above).
- **The spike's leaf 2 ("types, verifier, printer, JSON form")**: no JSON form of the IR; the IR never leaves the core.
- **The Rust plan's crate table**: add `bench-rt` (values, traps, budgets, primitives, encodings) between `bench-math` and `bench-eval`.

## Decisions this design makes

| Decision | Passed over | When the other would be right |
|---|---|---|
| A structured tree with nested expressions over numbered locals | SSA with a control-flow graph; A-normal form throughout | SSA once optimizations need it (it can be built from this, below the IR); full ANF if a backend needs every value named (places are already ANF) |
| Failing calls only in `TryCall` statements | failure as a result union written out everywhere; unwinding | a union if a backend wanted no special node (none does: C, GLSL and the interpreter all want the one node) |
| `inout` parameters are places | copy-in, copy-out written in the IR | if an engine could not hold a place across a call (all can; the overlap rule means a pointer is sound) |
| Flow's proofs trusted (`Unwrap`, `Switch` arms), not re-proved by the verifier | a verifier that re-proves narrowing | never as a verifier; the random-program generator tests flow and lowering together |
| Higher-order core functions as Bench bodies; the rest as primitives | all primitives; IR generated in Rust | primitives for one measured hot spot (above) |
| Specialize lambdas; defunctionalize only what would not end | defunctionalize all; closures | defunctionalize more if code size bites |
| Value semantics in the IR; copy-on-write per engine | explicit copy, count and drop nodes | in the memory LIR, below this IR, which is where C and wasm need them |
| Budgets by counted functions and loop nodes | explicit charge statements | when a compiled backend wants to merge charges |
| `f64` and `trap` as needs; needs computed once, on the IR | needs on the checked tree; GPU refusals in GPU lowering only | never both; the checker asks lowering |
| One runtime crate shared by both interpreters | two independent runtimes | if a second, independent oracle were wanted for the primitives (the spec's tests serve) |
| Persisted values: canonical binary with its schema; people: type-directed JSON | one format for both; tagged formats | — |
| No serialized IR | the spike's JSON form | if built IR were cached across sessions (a rebuild is cheap) |

## Size

Rough, in agent sessions, by the house's scale: the spike estimated 2,500 to 3,500 lines for a separate IR's types, verifier, printer and interpreter; lowering is as large again.

| Piece | Lines (est.) | Sessions |
|---|---|---|
| bench-rt: moving bench-eval's value, traps, budgets, primitives; the two encodings; conforming to the proposals | 1,500 moved, 1,000 new | 1 |
| bench-ir: type table, nodes, verifier, printer | 2,000 | 1 |
| lowering, first-order (monomorphization, places, failure, `inout`, optionals, `match`, constants, defaults) | 2,000 | 1 |
| lowering, higher-order (lambda specialization, the fallback, core bodies in Bench, needs) | 1,500 | 1 |
| IR interpreter with the trace hook, the `Engine` trait, `--engine` | 1,500 | 1 |
| parity: rule tests through both engines, ports, corpus, random-program generator | 1,500 | 1 to 2 |

## The leaves

To import under `T986AZ` (Bench modules and Bench IR in Rust). **Not imported by this pass.** At import: cancel `g0GRjV` ("bench-ir: types, lowering, verifier and interpreter"), superseded by these leaves; retarget `Kc6Hr9` (cpu-speed) and `4Czla0` (bench-gpu) from `g0GRjV` to `ir-parity`; add `rt` as a blocker of `DlGHRP` (wb-run hashes states with this encoding).

```yaml
tasks:
  - title: 'Ben picks the f32 vector spelling: vec2f, vec2<f32>, or no f32 vectors'
    ref: ir-spec-rule
    labels: [decision]
    desc: |
      Why: the Bench IR design (project/2026-12-04-bench-ir-design.md, "[decide.vectors-f32], the options") proposes vec2f, vec3f and vec4f as the f32 vectors a gpu lambda needs. The need is settled by Ben's GPU ruling (agree within tolerance or be refused); the spelling is a taste call. The other three proposals (int-pow, trap-names, budgets) were accepted by the main thread at integration (session 47).

      What: Ben picks (a) vec2f/vec3f/vec4f (recommended: WGSL's spelling, one name per type), (b) vec2<f32> with vec2 meaning vec2<f64>, or (c) no f32 vectors, computing f64 as f32 on the GPU. Record it in [decide.vectors-f32] and drop the word "proposal".
    criteria:
      - '[decide.vectors-f32] records Ben''s choice'
  - title: 'bench-rt: one runtime under both interpreters, and the value encodings'
    ref: rt
    blockedBy: [nyE9h1]
    desc: |
      Why: the IR interpreter is held to bench-eval traps and counts included, and parity is only cheap if both call the same primitives, so a difference between them is a lowering bug, not a hunt for whose split is wrong. wb-run (DlGHRP) also needs a canonical value encoding for state hashes and replay logs. Design: project/2026-12-04-bench-ir-design.md, sections "The two interpreters, and parity", "Values at the boundary" and "Traps".

      What: a crate crates/bench-rt holding the run-time value (Rc per heap value, copy-on-write by Rc::make_mut down a place's path; Bytes packed), TrapKind with the nine names of [decide.trap-names] and Trap { kind, file, span, function }, the budget and its counters, every core primitive (strings, list, map and set reads, parsing, formatting, number operations with their traps, math through bench-math) with its cell charge per [decide.budgets], and the Engine trait (call an entry with arguments and a budget; outcome or trap, plus step, depth and cell counts). bench-eval moves onto it: its value, trap, num and core_* modules are moved, not rewritten. Then the two encodings, one definition each, from the type information: the canonical binary form (version and schema header, untagged payload, every NaN written as one quiet NaN, -0 kept, map entries in insertion order) whose sha256 is the state hash, and the type-directed JSON form (the mapping in the design; strict reading with a path in each error), replacing whatever bench-eval's json.rs holds if it differs.

      Conform bench-eval to the accepted rulings (eval47 was asked to conform before landing; check what remains): a step charged after a callee's arguments and defaults, no step or depth for a core function (called by name or as a value), lambdas a core function calls charged, integer ** per [decide.int-pow], no Unsupported trap kind (an internal error in RunError instead). Serves the PEG playground (recursive unions and maps in both encodings) and the FM synth (event records in a replay log), beyond the founding examples.

      Out of scope: the IR itself. Risk: bench-eval may still be moving when this starts; coordinate through its leaf's notes.
    criteria:
      - bench-eval's tests pass on bench-rt with its own value, trap and primitive modules deleted, shown by cargo test
      - Both encodings round-trip every value kind (property tests over generated values), NaN payloads hash alike, and binary goldens pin the format
      - Each of [decide.int-pow], [decide.trap-names] and [decide.budgets] has a run-time test in bench-eval
  - title: 'Bench f32 vectors in the checker and the interpreter'
    ref: vecf
    blockedBy: [ir-spec-rule, nyE9h1]
    desc: |
      Why: [decide.vectors-f32] (if accepted) adds vec2f, vec3f and vec4f, the only vectors a gpu lambda can hold; bench-gpu (4Czla0) needs them, and fields is the founding example that does.

      What: the types, constructors, conversions to and from the f64 vectors, operators and functions in bench-check (core table and typing, with ok and bad tests citing the rule id) and bench-eval (every component operation rounded to f32), as LANGUAGE.md says. Seams: bench-check's core_table.rs and ctor.rs; bench-eval's vector code. Remove the rule's EXEMPT line from tests/coverage.rs once tested.
    criteria:
      - decide.vectors-f32 has passing and refusing checker tests and run-time tests, and coverage.rs no longer exempts it
  - title: 'bench-ir: the type table, nodes, verifier and printer'
    ref: ir-core
    blockedBy: [rt]
    desc: |
      Why: every later IR leaf builds on one set of types and nodes, and the verifier is the safety net after each pass (a finding is a kit bug, never the author's).

      What: crates/bench-ir with the interned type table (integer widths, f32 and f64, Char, String, Bytes, f64 and f32 vectors, lists with an optional max, maps, sets, tuples, optionals that never nest, nominal records, enums and recursive unions, closure unions, unit), the statements and expressions in the design's tables (TryCall the only home of a failing call; places with locals as indexes and keys; counted on each function), spans as FileId plus a byte range, and a printer whose text is what goldens compare. The verifier checks types per node, places, scoping, switch coverage, no nested optional, Retype only to a wider max, and that every failing call is in a TryCall. No serialized form. Design: project/2026-12-04-bench-ir-design.md, "The type table" and "The nodes".

      Out of scope: lowering (built by hand in this leaf's tests).
    criteria:
      - Each verifier rule has a test that builds a breaking program and sees its finding, and one that passes
      - Printer goldens exist for a hand-built program using every node kind
  - title: 'bench-ir lowering, first-order: functions, types, places, failure and inout'
    ref: ir-lower-a
    blockedBy: [ir-core]
    desc: |
      Why: the bulk of lowering, and enough to run first-order programs through the IR before lambdas exist.

      What: lowering from bench-check's checked tree (side tables keyed by syntax ids; read, never re-derived) from entry points: monomorphization by type arguments, demand-driven; records, enums, unions and match to Switch with binders; integer, float and vector operations to typed nodes; conversions; optionals, ?., ?? and narrowing (Unwrap trusted from flow); places with indexes and keys hoisted into locals in [decide.assign-order]'s order; compound assignment; with; failure (try, fail as an expression, match .ok/.failed, all to TryCall); inout as place arguments; parameter defaults evaluated at each call; constants as values computed by bench-eval at build time; spans per the design's trap-span rule. The verifier runs after lowering in every test. Serves optics and the calculator (first-order code).

      Out of scope: lambdas, the core's higher-order functions and needs (ir-lower-b).
    criteria:
      - Every first-order corpus file and port lowers and verifies, shown by tests
      - Printer goldens pin the lowering of each construct in the design's node tables
  - title: 'bench-ir lowering, higher-order: lambdas, the core bodies and needs'
    ref: ir-lower-b
    blockedBy: [ir-lower-a]
    desc: |
      Why: no function value may reach a backend; GLSL cannot have one, and C and wasm should not pay for one. Design: project/2026-12-04-bench-ir-design.md, "Lambdas: specialization and its fallback", "The core: primitives and bodies" and "Needs".

      What: lambda lifting (captures as leading parameters, stored in fresh locals where a lambda is kept in a local let); specialization keyed by function, type arguments and lambda shapes, demand-driven; the defunctionalization fallback for shapes that nest without end (detected as polymorphic recursion is in bench-check's src/recur.rs) and for function values chosen at run time: a closure union per parameter and an uncounted apply switch. The higher-order core functions (map, filter, flatMap, reduce, any, all, find, findIndex, sorted as [decide.sort]'s merge sort, List, unwrap) written as Bench bodies in bench-ir, checked by bench-check, with a test that each signature matches its core-table entry, specialized like user code, failing when their lambda fails (TryCall passing the failure up). Needs (f64, heap, text, loop, recursion, trap) per function with span and via, summed through calls; an API a gpu-slot check can call on one lambda. Serves the PEG runner (recursive unions, a lambda-heavy parser).
    criteria:
      - No lowered program holds a function type, shown by the verifier on every corpus file and port
      - A recursive function passing itself a new lambda each level lowers through the fallback and runs, shown by a test
      - Needs carry the span of their first cause and the via chain, shown by tests
  - title: 'bench-ir: the IR interpreter, its trace hook and wb bench run --engine'
    ref: ir-interp
    blockedBy: [ir-lower-a]
    desc: |
      Why: the IR's own engine: the oracle the GPU path is compared against, the debugger's step source, and the baseline the cpu-speed spike (Kc6Hr9) times.

      What: an interpreter over Bench IR on bench-rt (its values, primitives, traps and counters), implementing the Engine trait; budgets as the design's "Budgets" section says (counted functions on entry, loop passes, cells from bench-rt's charges); copy-on-write through borrows, with a test that builds a 100,000-item list by push in a loop in linear time; a per-node trace hook (node, span, values of the locals it touched) for the debugger (ZmcE7w); never a panic: an impossible state is RunError's internal error. In wb-commands, wb bench run gains --engine tree|ir.
    criteria:
      - The interpreter runs every first-order program ir-lower-a lowers, shown by tests
      - The push-in-a-loop test runs in linear time
  - title: 'bench-ir parity: both engines agree on values, traps and counts'
    ref: ir-parity
    blockedBy: [ir-interp, ir-lower-b, u4I3xT]
    desc: |
      Why: the IR is correct when it agrees with the reference interpreter (foundations §5: the reference interpreter is the spec's executable form). This is the IR's definition of done; the GPU and cpu-speed leaves wait on it.

      What: a runner that calls a case through both engines (the Engine trait) and compares outcome, trap (kind, file, span) and step, depth and cell counts exactly; bench-eval's run-time rule tests made engine-generic; the three ports (optics bit for bit on 1,000 rays, the PEG runner, the calculator) and the corpus; a seeded random-program generator of checked programs (no undefined behavior by design), including programs that run out of each budget. Slow sweeps are prerelease tests. A difference is settled by LANGUAGE.md; where it is silent, bench-eval wins and a decide entry is proposed. Record findings (each difference and its cause) in a dated doc.
    criteria:
      - Both engines agree on every rule test, port and corpus file, traps and counts included, shown by cargo test
      - The random-program generator runs a seeded sweep with no difference, shown by a prerelease test
      - A findings doc lists every difference found and where it was fixed
  - title: 'bench-ir: lowering the stage 2 forms'
    ref: ir-stage2
    blockedBy: [ir-lower-b, AhbIZw]
    desc: |
      Why: packages run their init, step and view render through the IR once the GPU path or compiled CPU needs them, and stage 2 adds forms this design does not cover in detail.

      What: detail this leaf when the modules leaf (AhbIZw) lands: builder values frozen at build time as constants; a builder's function-valued fields (p.<field>(…)), known at build time and so specialized like a passed lambda; ports as step parameters and out fields; Param. Open question: whether a view's render (Bench returning typed nodes, Ben's ruling) ever needs the IR, or only the interpreter. Serves the FM synth (ports and events) and Lens Bench (views).
    criteria:
      - A package from the stage 2 dogfood lowers and matches bench-eval under ir-parity's runner
```
