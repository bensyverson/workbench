# kit/ir: the core IR

The typed IR that runtime lambdas lower to and backends read (proposal §5). No dependencies and no Node built-ins, so it runs in the page.

```js
import { printKernel, formatJSON, showType, assignable, verify } from "./kit/ir/index.js";

formatJSON(kernel);   // the diffable JSON form: standard JSON, short nodes on one line
printKernel(kernel);  // a listing for people: one statement per line, effects as comments
verify(kernel);       // [] when the kernel keeps every invariant below; never throws (see "Verifying a kernel")
```

- **A kernel** ([`ir.d.ts`](ir.d.ts)) is a function plus its iteration space (`entity Mole`, `tick`, `render`): parameters, locals, a body of statements, the effects the body has, its `needs` (the CPU-only features it uses: `[]` in Bench, where V013 refuses any; see "The CPU tier" below), and the lambda's source.
- **Every node has a `span`**, `[start, end]` offsets into the kernel's `src`, the parser's `range`. Every expression has a type `t`; every statement has `effects` (`read Mole.ttl`, `write World.next`, `rng`, `emit whack`, …), and the kernel sums them.
- **Types:** `f64`, `f32`, `bool`, `str`, `null`, `void`, vectors (below), enums of strings (a dialect's carries `declared: true`; see below), entity references, optionals, lists with a maximum length (an array literal also records its exact length, `len`), structs, unions, dialect handles (`{ obj: "World" }`), a Dialect's nominal scalars (below), and `sampler`, a handle onto an image (below). A number is an `f64` or an `f32`, and the two never mix; a sized integer is a store rule on a place, never a value type. Why, and how it matches the DMG runtime: [the M1 plan](../../project/2026-11-23-m1-game-slice-plan.md), "Integer semantics in the IR". M1's kernels hold only `f64`.
- **Totals and bumps** (per-slot effects, leaf 8vQJOw). A place marked `total` is a shared f64 a Kernel only adds to: the statement `bump place, value` adds an f64 to it and records `bump Owner.name`; it never has a store rule, and a `store` to it is V006. A bump reads nothing, so the order the host runs Kernels in never shows inside one; reading a total records `read Owner.name`, and a Dialect keeps one slot from both reading and bumping it. The store rule `value` stores a value of any type unchanged and refuses nothing (a Definition API writable member: a vector, or a number the host may find non-finite after the run).
- **Evaluation is left to right**; `cond`, `and` and `or` are lazy. Statements that cannot sit inside an expression (stores, a query's loop) come before it, so the IR is never ambiguous about order.
- **Loops are bounded:** `for` names its bound (`param burst`, `const 4`), and `each` runs over a list of at most `max` items (a query's loop, or a `for…of`).
- **`concat`** is whole-list concatenation (`[...a, x, ...b]`): `parts` are lists in order, typed `{ list, max, len? }` with the maxes summed, the strict join of the parts' item types, and `len` summed only when every part has one. The verifier checks all three (V-codes). An `array` or `concat` whose items do not strictly join may instead carry a declared **union** item type that every item fits: kit/lower makes one where a list of a union is expected (a draw list's ops of several kinds, leaf `vcIzt1`).
- **`array`** is an array literal, typed `{ list, max, len }` with both its length (`len` is what makes a constant index below it non-empty: `itemAt` in `types.js`); `strictJoin` (next to `join` in `types.js`) is the closed-list join used for its items and for call-site parameters.
- **Enums come in two kinds**, told apart by `declared`. `{ enum: [...], declared: true }` (`dialectEnum` in `types.js`) is a dialect's closed set (sprite names, a choice param's options, buttons, an entity's `kind`) and is nominal. A plain `{ enum: [...] }` is what a string literal has, or the join of several. Both are assignable by membership, and either is assignable to `str`; they differ in `strictJoin`: two literal enums give the enum of every member, a literal enum joins a dialect enum only when all its members belong (giving the dialect enum), and two dialect enums join only when their members are the same.
- **`index`** is `of[index]`, typed `{ opt }`: out of range gives JavaScript's `undefined`, and a C backend would bounds-check it. **`helper`** calls one of the program's top-level helper functions by name; a helper has its own kernel, slot kind `helper`, named for the helper.

## f32 and vectors (M2)

The one change M2 makes to the core ([the M2 plan](../../project/2026-11-23-m2-shader-slice-plan.md), "Rulings"): `f32` and fixed-size vectors are value types.

- **`f32`** is a single-precision number. An `f32` `num` holds a value that is already an f32 (`Math.fround(v) === v`), so the JSON form says exactly what the kernel means; the listing prints it as the shortest decimal that rounds to it (`f32Text` in `print.js`: `0.1`, not `0.10000000149011612`). Arithmetic on two f32s gives an f32, rounded each time. **Conversions are explicit** ops: `f32` rounds an f64 to the nearest f32, `f64` widens an f32 exactly. There is no implicit conversion anywhere: an operator never takes one of each.
- **A vector** is `{ vec: n, of, name? }`: `n` (2, 3 or 4) components of `f32` or `f64`, read as `.x`, `.y`, `.z`, `.w` (a `field` node; no swizzles, which the [sketch survey](../../project/2026-11-23-uncommon-math-sketches.md) found no use for). A `vec` node builds one from its components, in order. There are no integer or bool vectors.
- **Operators on them:** `add`, `sub`, `mul`, `div`, `neg`, `pos` are componentwise over one vector type; `mul` also takes a scalar of the vector's scalar type on either side, and `div` a vector then a scalar. `rem` and `pow` take two of one scalar type (f64 or f32). Compares take two numbers of one type. The bitwise operators take f64s only. Vectors are not compared, ordered, or tested for truthiness. M1's rules for f64 operands are unchanged.

**Choice: operators are typed `op` nodes, not intrinsic calls.** `uv + k * q` lowers to `add(uv, mul(k, q))` with vector types, and the listing shows them as `add.vec2(…)`. Why: the IR already resolves operators on their operand types (`lt` and `eq` take numbers or strings), and f32 arithmetic needs the same overloaded `add` anyway; this is what D1 means (an operator's meaning comes from its operands' types); a GLSL backend maps it one to one; and the verifier's `OPS` table stays the one place an operator's typing is stated. The cost is that a backend must look at types, not just at the op: the JS backend refuses f32 and vector ops (and `vec` nodes) with an error rather than emit JavaScript's `+` on them, until job ZDCBUt teaches it.

**Choice: a dialect's vector type is the structural vector plus a `name`.** `dialectVector("color", 3, "f32")` (in `types.js`) is `{ vec: 3, of: "f32", name: "color" }`, nominal like a `declared` enum. Types compare by their fields, in any key order (`sameType`), so `color`, `vec3` and the structural `f32x3` are three different types: none is assignable to another (a vector of n `T` is assignable to a read-only list of `T` that holds n, below), `strictJoin` joins none of them, and no operator mixes them (the general `join` makes a union of them, as of any two types, but a Kernel never holds a union that mixes number types, an f32 or a vector among them, at any depth: V003, and lowering reports the mix as L003 first). Why a field and not a wrapper type: the shape a backend needs is right there in every vector type, a backend that does not care about names ignores one field, and `strictJoin` needed no new rule (it stays a closed list). A vector without a `name` is structural and prints by its shape (`f32x3`); lowering gives every vector a dialect declares its name.

**A vector is a list of its components where a read-only list is expected** (2026-11-29, leaf `0AGJwU`). A vector of n `T` (a Dialect's or a structural one) is assignable to a list `{ list: T, max }` with `max` at least n, a `len`, if any, of n, and neither `mut`, `grow` nor `with`: in JS a vector is an array of its components, as a list is, so nothing converts. So a Dialect's own `vector(2, "f64")` is a Draw point (`[f64; 2]`), and a state list of it a `line`'s `points`. The reverse is not (a list is no vector), vectors stay nominal among themselves, and `strictJoin` is unchanged, so an array literal mixing a vector and a pair (`[s.at, [0, 0]]`) is still L003; the general `join` of the two is the list. GLSL takes no lists, so no shader sees it. Until then a vector was never a list, and both Lens Bench legs' first picture was refused.

**A mutable list's item type is exact** (2026-11-29, review `bZ1loy`). A list is assignable to a `mut` list only when it is `mut` and both name the same item type (or one side's item is `unknown`, an empty list not yet typed or an error already reported); a read-only target still takes any item type the source's is assignable to. The two lists are one array, so a store through a list of a wider item would put that item in the narrower list: until this rule, `b = a; b.push(l)` with `a` a growable list of 2-vectors and `b` one of `[f64; 3]` lowered and verified, and `a`, typed a list of 2-vectors, held three numbers (the same held for a list of `[f64; 2]` under one of `[f64; 3]`, before vectors were lists).

`showType` writes a list whose max is `Number.MAX_SAFE_INTEGER` (the open bound kit/draw's `OPEN` and kit/define's `OPEN_MAX` give a list with no max of its own) as `[T; any length]`, not the number.

## Nominal scalars (M3)

A Dialect's **nominal scalar** is `{ scalar: name, of: "f64" }` (`dialectScalar` in `types.js`): a named type stored as an f64, such as the data Dialect's `date` (milliseconds since 1970-01-01, UTC, as `Date.getTime()` gives). The core knows it only as "a named scalar backed by f64"; what the name means is the Dialect's, through its intrinsics.

- **It is nominal**, as a Dialect's vector is: `date`, `stamp` and `f64` are three types, none assignable to another, `strictJoin` joins none of them, and a union that holds one beside any other member (at any depth) is V003, so a ternary of a `date` and a number never lowers.
- **It compares with its own kind only**: `lt`, `le`, `gt`, `ge`, `eq` and `ne` take two of one scalar (and `eq`/`ne` a possibly-empty one and `null`, as for any value). No arithmetic, sign, bitwise, conversion or `concat` operator takes it, and `truthy` does not either (it is always present, and the one stored as 0 would read as false); a possibly-empty scalar is tested with `present` (any optional, which is neither null nor undefined: what `x != null` means) or compared with `null`, so the epoch stays present.
- **A backend reads it as its backing**: the interpreter and the JS backend hold a plain number. The first LIR stage has no f64 and refuses it (R002), so a Kernel that holds one is JS-only.

**Choice: a type of its own, not an f64 with a `name`.** A vector already carries its shape, so a `name` beside it was enough; an f64 is a string type, so a named one needs an object. A separate kind also means every rule that tests `"f64"` (arithmetic, the `for` counter, store rules) refuses a scalar without being told.

## The sampler (leaf LUSPEC)

`sampler` is a handle onto an image a Kernel only samples, for shaders that read a texture (the GPU renderer's `image` and `tiles` shaders, an `Image@px` input: [the draw-list draft](../../project/2026-11-26-draw-list-draft.md), "The shader backend"). The core knows nothing of how it is read: a Dialect's intrinsics take it (fields' `sample(img, p)` and `imageSize(img)`), and each backend spells them.

- **Where one may stand.** A sampler-typed expression is a `load` of a read-only place (a uniform) or a `local` that is a Kernel parameter, and it stands **only as an argument** of a `call`, `method` or `helper`. A `let`, `const` or `temp` of type sampler, a sampler operand (`eq` included), a condition's arm, a receiver (`img.width`), a stored or returned sampler, and a Kernel that returns one are V002. A type that holds a sampler inside it (a list of them, an optional, a struct field, a union member) is V003.
- **Why so strict.** It is GLSL's rule for opaque types (a `sampler2D` is a uniform or an `in` parameter, never a local, an operand or a ternary's arm), and the kit's backends must agree: a Program the interpreter runs must also be a shader. Lowering refuses each of these first, as L018 ([kit/lower](../lower/README.md)), so the verifier's V002 stays a kit bug.
- **Lowered Programs only.** "Every backend accepts the same Programs" holds for Programs that lowering produced. The verifier does not check an intrinsic's argument types (a Dialect declares its signatures, and lowering checks calls against them), so hand-built IR that passes a sampler to `length` verifies and emits GLSL, which a shader compiler then refuses; lowering refuses the same call as L003.
- **Its value** at run time is the host's: a `SamplerImage` (`{ width, height, data }`, RGBA bytes, row 0 the bottom; [kit/interp](../interp/README.md)), passed whole by the interpreter and the JS backend.
- **A plain named type**, like `bool`: `showType` prints `sampler`, it is assignable and joins only to itself, and `isSampler` / `SAMPLER` in `verify-rules.js` name it for the stages that test it.

The listing of preset 04's `Mole.onFrame`:

```
kernel Mole.onFrame#0(self: Mole) -> void  ; entity Mole
  ; effects: read Mole.up, read Mole.ttl, write Mole.ttl, write Mole.up
  if self.up {                             ; read Mole.up
    let t0: f64 = sub(self.ttl, 1)         ; read Mole.ttl
    store.u16 self.ttl, t0                 ; write Mole.ttl
    if eq(t0, 0) {
      store.bool self.up, false            ; write Mole.up
    }
  }
```

Goldens for it and the spawn timer are in [`scripts/dmg-lower/test/golden/`](../../scripts/dmg-lower/test/golden/).

## The CPU tier (stage 1)

[The CPU tier draft](../../project/2026-11-27-cpu-tier-draft.md) adds to this IR rather than making a second one. A Kernel lowered under the tier carries `tier: "cpu"` and records its `needs` (`loop`, `recursion`, `heap`; `text` and `fnref` are later stages). New nodes: the statements **`while`** (`do: true` skips the test before the first pass), **`setItem`** (`of[index] = value`, evaluated in that order; an index that is not a whole number inside the list traps `index`), and a `for` whose `bound` is **`run time`** (`RUN_TIME` in verify-rules.js: nothing bounds it but the step budget); the expressions **`pop`** (of a list local, typed `{ opt: item }`) and **`cap`** (a growable list where a list of at most `t.max` is expected; it traps `capacity` when longer). `push` may change any local whose list is mutable, not only a temporary. A list type may be **growable** (`grow: true`, with `max` at `GROWABLE_MAX`, the cell budget's default, and no `len`) and **mutable** (`mut: true`, on a growable list only); `growable(item, readOnly?)` makes one, `holdsGrowable(t)` finds one at any depth (`holdsMutable(t)` a mutable one). A mutable list is assignable where a read-only one is expected, never the reverse; `strictJoin` joins a growable list with any list whose item type joins (growable, and mutable only when both are), and Bench lists still join only when identical. `showType` writes `[f64; growable, mutable]`. **Traps** ([`trap.js`](trap.js)) are one shape for every backend: `trapError(kind, span, kernel, line, limit)` is an Error carrying `trap: { kind, span, kernel, line }` (`Trap` in ir.d.ts; kinds `steps`, `depth`, `cells`, `index`, `capacity`), its message naming the budget (`the step budget (500) ran out in p.breaks at line 3`); the interpreter calls it and emitted JS embeds its source (`TRAP_SOURCE`). `DEFAULT_BUDGET` holds the budgets' defaults: 10 million steps, 10 million cells, and a depth of 372, set from a measurement ([scripts/cpu-depth](../../scripts/cpu-depth/README.md)). `printKernel` lists needs, and `tier cpu` beside the space.

## Verifying a kernel

[`verify.js`](verify.js) checks a kernel against the invariants above, reading the kernel alone (no environment, no dialect). It is the safety net after every stage that makes or rewrites a kernel: a diagnostic is a bug in the kit, never in the author's program.

```js
verify(kernel);                     // [{ code, message, path, span }], [] when clean
verify(kernel, { partial: true });  // a kernel lowered alone, or before inference settles: `unknown` may stand for a type not yet inferred
verify(kernel, { tier: "cpu" });    // the CPU tier's profile; the default is Bench's
```

`path` locates the node (`body[0].then[1].value`); `span` is its span when it has a valid one. Lowering runs it (partial) on every kernel it makes when `switches.verify` is on ([kit/lower](../lower/README.md)); `npm test` turns it on. A finished program's kernels are verified without `partial`: `scripts/dmg-lower/test/verify-corpus.test.js` checks every kernel of every preset and the goldens.

| Code | Invariant broken |
|---|---|
| V001 | A node of no known kind, or missing a field its kind has (checked first; when it fails nothing else is) |
| V002 | A type that disagrees with the node's operands or its kind; a sampler anywhere but as a call's argument, a sampler that is not a load or a parameter, a sampler local, a Kernel returning a sampler |
| V003 | A type no kernel may hold: `unknown` (unless partial), a type variable, a list without a whole-number `max`, `len` past `max`, an empty enum, a one-member union, a nested or empty optional, a vector of other than 2–4 components of `f32` or `f64` or with an empty `name`, a nominal scalar not backed by `f64` or with an empty name, a type holding a sampler inside it, a union that mixes number types, or holds an f32, a vector or a nominal scalar beside members that do not (at any depth: `[f32] | [f64]` and `{a: vec2} | {a: color}` count; two lists of one item type that differ only in length do not) |
| V004 | A name used where nothing binds it, or a binder whose name is not among the kernel's locals |
| V005 | A name bound twice, or declared twice among parameters and locals |
| V006 | A `set` or `push` of a parameter or `const`, a `store` to a place without a store rule or to a total, or a `bump` of a place that is not a total |
| V007 | A statement whose recorded effects miss what it does; an effect with no known verb |
| V008 | Kernel effects other than its statements', deduplicated in first-seen order (depth first) |
| V009 | A loop that is not bounded; in the Bench profile, any `while` or a `for` bounded at `run time` |
| V010 | A `break` or `continue` outside a loop |
| V011 | An expression, statement or kernel span that is not integer `[start, end]` inside `src` |
| V012 | A kernel whose JSON form does not read back the same (`Infinity`, `NaN`, `-0`, a function, a cycle) |
| V013 | In the Bench profile (the default): a kernel that records a need (`needs` is `[{ need, span, via? }]`), a `setItem`, `pop`, `cap` or a change to a list that is not a temporary, or a type holding a growable list. In the CPU profile (`{ tier: "cpu" }`): a need it does not have yet (`text`, `fnref`), or a use of a loop or the heap in the kernel's own body that `needs` does not record (a callee's need, recorded `via` it, counts). A kernel with no `needs` list at all is V001 |

**Readings.** Where the spec above is silent, the verifier takes what lowering produces:

- **f32 and vectors.** A `num` is finite and never negative zero (write the negation of 0), and an `f32` `num` holds an f32 value. A `vec` node has one item per component, each of the vector's scalar type, and a vector type. A component read is `x`…`w` up to the vector's size, typed by its scalar. Operators follow `OPS` (see "f32 and vectors" above); a vector operator's result is its vector operand's type, name included. In a partial kernel an `unknown` operand yields to the other (an `unknown` times an f32 may give that f32 or a vector of f32s).
- **Types agree** exactly for literals (a string is the enum of its value), a load (its place's type), `index` (`itemAt`, or the list's item type, not possibly empty, inside a `for` that counts to the end of that list: see "Loop-index reads"), `array` (`{ list, max: n, len: n }` of the items' strict join), `cond` (the `join` of its arms), `field`, and a place's store rule (`bool`, `enum` with the same values, the `f32` rule on an f32 place, `value` on any type, any other numeric rule on `f64`). A `let` has its value's type, except that a `let` local may widen a string literal to `str`; `set`, `store`, `push` and `return` take any assignable value. A `local` has its binding's type, or the binding's type made non-empty (narrowing).
- **Effects** are what the IR shows: a call's recorded effects, `call Owner.name` for a method and `call name` for a helper, `read Owner.name` for loading a writable place or a total (a place with a store rule, or `total`, is state), `write Owner.name` for a store, and `bump Owner.name` for a bump. A statement's effects cover its own expressions', not its nested statements'. A read of a read-only place (`read frame`) is the dialect's to decide and is not in the IR, so it is not checked; nor are a call's argument and result types, whose signatures live in the environment.
- **Loop-index reads.** Inside a `for` whose test is `i < xs.length` on a local list `xs`, whose counter starts at a whole number from zero up, and whose body never sets or pushes `xs` (and, for a growable list, could not shorten it under any name: no `pop`, and no call handed a value whose type holds a mutable list, `mayShorten`), an `index` of `xs` by the counter `i` may be typed the list's item type, not possibly empty (it may also keep `itemAt`'s possibly-empty type; lowering does where the read is checked or bound); the verifier works that out from the loop it is inside, with no flag on the node, and anywhere else the type must be `itemAt`'s (V002).
- **`??`** has no node: lowering reads the left side once into a `temp` of its optional type, and the value is `cond(present(temp), <temp, narrowed>, right)`, or a temporary set in an `if` when the right side needs statements.
- **Bound before use** is block scoping: a `let` binds to the end of its block, `for` binds its counter for its test, update and body, `each` its item for its body, and each branch of an `if` is a block. A `let` with a null value counts as bound; definite assignment is not checked.
- **Bounded loops.** A `for` counts from an integer literal (maybe negated) or a param, in the type of its start (an f64, or an f32 where the Dialect's number type is f32), tests `counter < bound` or `<=`, steps by exactly `counter = counter + 1`, and nothing in it changes the counter. Its `bound` names what its test compares against: `const N` (within the counter type's exact range: 2^53 - 1 for an f64 counter, 2^24 - 1 for an f32 one, since an f32 `i + 1` stops changing `i` at 2^24; the start is held to the same range), `param name`, `size ≤ max` (a list's length), or `size name` (a read-only place its Dialect declares a size with `Member.size`, such as the DMG grid's rows and cols, or a fields param with a `max` of at most 2^24 - 1; a read-only place alone is not a size, since `w.frame` grows for the whole run). An `each` runs a whole number of times equal to its list type's `max`. Recursion spans kernels, so lowering checks it (L007).
- **`unknown`** marks an expression that failed to lower, and lowering makes no kernel then. But a lambda lowered without its program's signatures (`lowerLambda` alone, or `lowerProgram` before inference settles) gets `unknown` for a method's or helper's result, so lowering verifies with `partial`.

**Extending.** A new expression or statement kind adds an entry to `EXPR` or `STMT` in `verify.js`, to the shapes in `verify-shape.js` and to the child lists in [`../query/walk.js`](../query/walk.js); a new operator or value type adds to `OPS` or `typeProblem` in `verify-rules.js`. A stage below the IR gets its own entry point beside `verify`.
