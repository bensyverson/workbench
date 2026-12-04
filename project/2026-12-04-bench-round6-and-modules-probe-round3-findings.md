# Findings: Bench core round 6 and modules probe round 3 (one combined run)

*2026-12-04, session 44, leaves `t00CMi` and `0bsBsX`. One blind run of four legs, with Sonnet and Haiku on each task:*
- *the core's [round 6](../scripts/bench-lang-trial/drafts/round6/bench.md), which is [round 5's table](2026-12-04-bench-language-trial-round5-findings.md) plus unconstrained generic functions, on task 5, a port of Lens Bench's ray tracer (`task-optics.md`);*
- *[modules4](../scripts/bench-lang-trial/drafts/modules4/modules.md), which adds names that carry a type, union-list builder fields, `reads` and names from a glob, on the data workbench (`task-data-module.md`). In it the Program decides each column's type: design 2.8 rule 6, which neither earlier probe tested.*

*Briefs: `LEG-PROMPT-R6M4.md`. Ports and reports: `scripts/bench-lang-trial/legs/round6/` and `legs/modules4/`.*

## The numbers

- **Optics:** marks with `grep -c` (`GUESS:`, `DIFFERS:`, `REWRITE:`) over `optics.bench`.
- **Data:** `bash scripts/bench-lang-trial/check-modules.sh <leg folder>`, which flagged nothing in either leg.
- **Lines:** `wc -l` in both.

| Leg | Difficulty | Lines | Marks | By hand |
|---|---|---|---|---|
| optics, Sonnet | 2 | 343 | 9 GUESS / 4 DIFFERS / 8 REWRITE | The trace core keeps every operation in the original's order. A three-argument `hypot` (guessed). `Field` is a union |
| optics, Haiku | 4 | 347 | 10 / 5 / 10 | The same core. It nests `hypot(hypot(a, b), c)` and marks DIFFERS. `Field` stays one record |
| data, Sonnet | 4 | 503 + 24 | 10 GUESS / 4 STRAIN | It meets the task. The Program is 24 lines and no string stands for a column. `check` finds a column read before it exists using `reads` |
| data, Haiku | 5 | 623 + 42 | 7 / 3 (8 more guesses it lists unmarked) | It meets the task, at a cost: rows split into maps by type (`r.nums[units]`), and three derive steps and a `Key` union per column type |

**Optics: both ports kept the tracer's floating-point operations in order, and both left vectors unused for the same reason.** Neither knew in what order `dot` sums, and the task asked for the original's bits. Neither used `fails`, since the source has no failure.

**Data: typed names work where the Program reads a column it named, and fall short where the module handles a column whose type it doesn't know.** Sonnet:

```
.derive(revenue, f: (r) => (r[units] ?? 0) * (r[price] ?? 0))
```

That reads `units` as an `f64?`, and `revenue` declared again by the group (`shared`) is clean. A chart's `y: Column<f64>` refuses a text column through its type alone.

## Modules: what the legs hit

| Finding | Legs | Recommendation for modules5 |
|---|---|---|
| **The type of a row cannot be written.** `[Col<T>: T]` appears only with a concrete key, so neither leg could declare a field or a parameter of that type. Sonnet guessed `type Row = [Column<T>: T]`. Haiku read the rule as "no typed map at all" and split rows into `nums`, `texts` and `flags` | 2 | In `[<Name><T>: <V>]`, `<T>` belongs to each entry: the type is complete and may stand anywhere (a field, a parameter, an alias, a case's field), with no type parameter on the function. Show one in an alias |
| **A column whose type isn't known can't be ordered or tested for empty.** Sort by any column became three cases in Sonnet's module, and a `Key` union per type in Haiku's. Group by any column needed `contains` guards | 2 | **The kind lists its types:** `name <Name><T in f64, String, bool>`. Through a name of any of them, a read compares with `==` and `<`, prints, tests `== none`, and can be part of a map key. Passed over: a `match` on the type, or keeping only `==` (the task needed order) |
| **Per-table chains or one flat list.** Sonnet read "names declared inside it belong to it" as scope and put every step in one list, with a `table` step starting each table. Haiku nested `.table(big, TableB()…)` and guessed where the chain goes | 2 | Every name a Program declares is in its one scope, nested builders included: "belongs to it" means the name is found in that builder's value. Show the nested call, `.<f>(<new name>, <B2>().<step>(…))` |
| **A field that takes one of two name kinds** (a table starts from a source or a table). Both legs wrapped it in a union, `start: .source(orders)` | 2 | A union whose cases each hold one name is written with the bare name: `.start(orders)`, with the case found from the name's kind |
| **Declaring a list of names with no values** (`text: [date, region]`). Sonnet invented an empty record (`date: .()`). Haiku used one step per column | 2 | `[new <Name>]` as a field or case field: each item declares a name |
| **May a Program's lambda call functions?** (`g.total(revenue)`) | 2 | Yes: any pure function in scope. The limit is on what a lambda captures, not what it calls |
| **A lambda that may give nothing** (`(Row) -> T?` for a cell that may be empty) | Sonnet | `[<Name><T>: (<P>) -> <T>?]` fixes `<T>` without the `?`. Say so |
| **Kinds sharing a spelling** (`orders` as a source and as a column). Haiku renamed its column `orderCount` | 2 | Names of different kinds may share a spelling; the place's type decides. Say it once, beside the rule for a `let` |
| **Program names on an event input** (`pick.table`) | Sonnet | Checked on arrival, as data-file names are |
| **`reads` from a helper `check` calls**, and a union case in a builder list holding a lambda | Haiku | Both allowed: any build-time code may call `reads`, and a function may sit anywhere inside a builder value |
| Rule 4 of `task-modules.md` (full types on every top-level declaration) against the untyped Program `let` | Haiku | The task's fault: exempt a Program's `let` |

## Core: what the legs hit

| Finding | Legs | Recommendation for round 7 |
|---|---|---|
| **The order of vector operations** (`dot`, `length`, `normalize`) | 2 | State it: `dot` is `a.x*b.x + a.y*b.y (+ a.z*b.z)` from left to right; `length` is `sqrt(dot(v, v))`; `normalize` is `v / length(v)`; `+ - * /` go component by component |
| **`hypot`'s arity**, and **`sign(0)`** | 2 | `hypot` takes two or three arguments; `sign` gives -1, 1, 0 for ±0 (keeping the sign), and `nan` |
| **`{x:.n}` against `toFixed`.** The draft said halves go away from zero but not of which value, and not what a negative that rounds to zero prints | 2 | **As `toFixed`:** it rounds the exact binary value, an exact tie goes away from zero, and a negative that rounds to zero prints `-0.00`. That is JavaScript's rule, and it settles 1.005 (prints `1.00`) |
| **`slice` with one bound** (`lines.slice(1)`) | 2 | `<b>` defaults to the end, for strings and lists |
| **`findIndex`** | 2 | `findIndex(<test>) -> int?` |
| **What `toF64` does with blank text**, and whether it trims | 2 | It doesn't trim, and `""` gives `none`. A port of `Number(<s>)` marks DIFFERS. Add the row to "Coming from JavaScript" |
| **The `else` of `if <x> != none`** | 2 | It narrows too: the `else` of `== none` sees a `<T>` |
| **`for _ in`**, and an unused loop name | 2 | `_` is allowed as a loop name; an unused name is not an error |
| **A local that shadows a kit constant** (a local named `inf`) | 2 | Allowed, as for library functions; say so |
| **A list's own changing functions on a value** (`<xs>.push(<x>)`) seemed to contradict "a call on a value cannot pass it inout" | Haiku | Say the list's and map's own functions (`push`, `removeFirst`, `truncate`, `swapAt`, `insert`, `remove`) are called on the `var`, and the `inout` rule is for your functions |
| **A deferred `let` assigned in each arm of a `match`** | Sonnet | Counts, as for `if`; say so |
| **Opening optionals inside an expression lambda.** A cell read is a call result, not a local, so narrowing can't open it. Sonnet wrote `(r[units] ?? 0) * (r[price] ?? 0)`, which makes an empty cell 0; Haiku needed two `let`s and two `return none` lines to multiply two cells | 2 (data) | **`unwrap`**, after Plot's `.unwrap(<optional>) { … }` (John Sundell's Swift HTML DSL; Ben's pointer, 2026-12-04): `unwrap(<a>, <b>, (<x>, <y>) => <expr>)` gives the result, or `none` when any argument is `none`, with one to three optionals. `unwrap(<a>, (<x>) => <expr>, else: <v>)` gives a plain value. It is an ordinary generic function (`fn unwrap<A, R>(<a>: A?, <f>: (A) -> R) -> R?`), so it needs no new rule. Passed over: `if let` (ruled out in round 3) and `<x>?.map(<f>)`, which opens only one optional |

Generic functions were used only in the data legs (`sortBy<T>` with a `less` parameter, `before<T>`). They served wherever a single `<T>` fit, and the modules row above covers the per-entry case.

## Recommendation

1. **Modules5 adopts the modules table.** Two rows carry weight:
   - **the row type**, since the per-entry `<T>` is what the design's rule 6 rests on;
   - **the kind that lists its types** (`<T in f64, String, bool>`). It is a closed list of types, not a trait, so the core still has no constraints. If Ben would rather keep generics free of any list, the other answer is a `match` on the type in the module, which costs a case per type in every module that handles columns.
2. **Round 7 of the core adopts the core table.** All of it states what was left unsaid, with no new ruling.
3. **Rerun the data task on modules5**, together with the next core task, as one run. The data legs' difficulty (4 and 5) is the signal; the optics legs' (2 and 4) came from small gaps that the table closes.
4. **Probe 3 answers the open question:** Program-dependent types can come from names. A Program wrote its columns as names and read them typed in its lambdas, with no generated fields and no strings. What failed was the module's side, which the two weighted rows address.

## Adopted (same session)

- [Round 7 of the core](../scripts/bench-lang-trial/drafts/round7/bench.md) adopts the core table, including `unwrap`. It also extends narrowing to map reads `<m>[<k>]` whose map and key can't change, as the way to open a cell in a block. Ben asked whether `unwrap` argues for `if let`. The answer: narrowing failed only because it couldn't reach a map read, so round 7 extends it rather than reversing round 3's ruling. `if let` would be the right call if the rerun's legs still stack `let` plus `return none` blocks with both forms available.
- [modules5](../scripts/bench-lang-trial/drafts/modules5/modules.md) adopts the modules table. The kind lists its types as `name <Name><T in f64, String, bool>`, and an any-typed read is a `<Name>.Value?` that orders, prints and keys a map.

## Open, for a later probe

- **Filters as values, after Vapor's Fluent** (Ben's pointer): `.filter(\.$mass > 5)` builds a predicate from a key path and an operator instead of a closure. A module could then see which columns a filter reads without `reads()`, check it, and lower it to a query. Bench has no operator overloading, so the spelling would be a step such as `.filter(<column>, .atLeast, <value>)`, which reads less plainly than a lambda. Weigh it when key paths (design 2.7) are probed.
