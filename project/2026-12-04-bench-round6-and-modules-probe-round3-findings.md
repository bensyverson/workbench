# Findings: Bench core round 6 and modules probe round 3 (one combined run), and their rerun on round 7 and modules5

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

## The rerun: round 7 and modules5

Fresh legs on the same two tasks (`LEG-PROMPT-R7M5.md`; `legs/round7/`, `legs/modules5/`). Marks are counted the same way as above.

| Leg | Difficulty r6 → r7 | Guesses | Other marks | Lines |
|---|---|---|---|---|
| optics, Sonnet | 2 → 2 | 9 → 3 | DIFFERS 4 → 3, REWRITE 8 → 7 | 343 → 354 |
| optics, Haiku | 4 → 3 | 10 → 4 | DIFFERS 5 → 4, REWRITE 10 → 6 | 347 → 285 |
| data, Sonnet | 4 → 3 | 10 → 10 | STRAIN 4 → 7 | 503 + 24 → 389 + 33 |
| data, Haiku | 5 → 4 | 7 → 8 | STRAIN 3 → 2 | 623 + 42 → 421 + 31 |

**Optics: both legs now trace with `vec3`, with the same bits.** Sonnet's `b` is `dot(vec3(p.x, p.y, lz), d) - s.r * d.z`, and its refraction is `d = d * eta + normal * f`. I checked by hand that each matches the original's operations in order; the multiplications only swap their operands, which is exact. Both used `findIndex`, `slice(1)` and the stated `hypot` and `sign` without a guess.

**Data: both Programs became what the design aimed at.** Each table is a chain of its own, and `.from(orders)` chooses its case by the name's kind. One `sort` takes a column of any type. `unwrap` opens the cells:

```
.derive(revenue, f: (r) => unwrap(r[units], r[price], (u, p) => u * p))
```

Neither Program has a string for a column, and the modules shrank by a fifth and by a third. The guess counts held level because the guesses moved: none is about the row type, ordering or scope any more. Every remaining guess is about notation:

| Finding | Legs | Recommendation for modules6 |
|---|---|---|
| **May a union case take `<T>`?** modules5 says a case may write `<T>`, but the core says unions are not generic. Haiku believed the core and wrote three derive cases | Haiku | The core says it: unions are not generic, **except** that a builder union's case may use a `<T>` its own fields fix together (modules). Show one being matched |
| **`[new <Name><f64>]`**, and a `Col<f64>` going where a `Col` is expected (into a `[Col]`) | 2 | Both allowed: a typed name is a name of its kind. Say so |
| **Labels on a case with one field** (`.filter(keep: …)`, `.limit(n: 24)`) | Sonnet | A case or record with one field takes its value with no label |
| **A Program's param must be named twice** (`.param(minUnits, minUnits)`) | Sonnet | A top-level `param(…)` in a Program file is the slider; no builder field lists it. Say so (Haiku assumed it) |
| **The empty map of an alias** (`Row()` or `[]`) | 2 | `[]` where the type is known, as for lists; say it covers maps |
| **`push` on a `default:` place** (`groups[key, default: []].push(r)`) | 2 | Allowed; a list's own changing functions work on any place |
| **A count in a column** (`f64(g.rowCount())`); Haiku added `int` to the kind's list | 2 | The module's choice: a kind may list `int` |
| **A derived cell that may be empty** (Haiku wrote `?? 0.0`) | Haiku | The task's own rule (a lambda may give nothing) was in modules5; the leg missed it. No change |

## Where it stands

**Probe 3 is answered, and the module side converged on the rerun.** Program-dependent types come from names: the Program names its columns, and its lambdas read them typed. A module can handle columns whose types it doesn't know through `<Name>.Value`, ordered and usable as keys. What is left is notation, listed above, plus namespacing (agreed with Ben, top of the design doc), which needs a two-package leg. The core's round 7 left Sonnet's optics port at 3 guesses, and every one of those is a point to state, not to rule on.

## Modules round 6: two packages (round 8, modules6)

Two fresh data legs on `task-data-module2.md`: the same task, with library packages `csv` and `stats` whose exports clash with each other (`count`), with the core (`min`, `max`) and with a leg's own row type (`Row`). Brief: `LEG-PROMPT-M6.md`. Files: `legs/modules6/`. Marks from `check-modules.sh`, which flagged nothing.

| Leg | Difficulty | GUESS / STRAIN | Lines | How it settled the clashes |
|---|---|---|---|---|
| Sonnet | 4 | 12 / 4 | 416 + 36 | `Row as CsvRow`; didn't import `count`; `stats.min` and `stats.max` qualified (one guess: qualifying a name the braces imported) |
| Haiku | 5 | 6 / 3 | 440 + 32 | `Row as CsvRow` (one guess: `as` on a type); `min as minOf`, `max as maxOf` |

**The namespacing rules worked as agreed.** Each leg settled every clash, one by qualifying and one by renaming. Neither guessed at the rule itself: both guesses were about its reach. The Programs lost their one-field labels (`.filter((r) => …)`, `.limit(24)`), and both read in a sentence each. The difficulty rose against the rerun (3 and 4). The legs are fresh and the task is larger, and every guess they marked is about writing the module's internals. Both asked for one worked example of a case with a typed-name map, read back by a pattern, `for (c, f)`, `.keys` and `reads`.

| Finding | Legs | Recommendation for modules7 |
|---|---|---|
| **The core's names force a module to rename.** Sonnet exported `sumOf` and `minOf`, not `sum` and `min`, because a Program calling the module's `min` would hit the core's: "A language author ends up bending names to avoid the core." | Sonnet | **The core is a prelude:** your own declarations and the names you import shadow its names, and `core.<name>` reaches the core's. A clash between two packages, or between a package and your own declaration, stays refused, as agreed. Rust and Swift resolve their preludes the same way. Passed over: keep refusing (today's draft), or let a call on a value choose by the first argument's type, which is overloading and is ruled out |
| **A package by its name alone.** Sonnet wanted `use "stats"` to import nothing but make `stats.<name>` available; Haiku wanted a prefix for a whole package | 2 | `use "<package>"` with no braces: every export is reached as `<package>.<name>`, and nothing enters scope bare |
| **`as` on a type**, and qualifying a name the braces imported | 2 | Both allowed; say so |
| **`reads` on a stored function value**, not only a lambda written in place | Haiku | Allowed: a builder's function value is a lambda the Program wrote |
| **A worked example** of a case with a typed-name map and a shared `<T>`, read back | 2 | Add one, written with placeholders |
| **Every cell read is optional**, even for a column known to exist at that step | Haiku | No change: cells may be empty by the task's own rule, and `unwrap` was the leg's own answer |

## Open, for a later probe

- **Filters as values, after Vapor's Fluent** (Ben's pointer): `.filter(\.$mass > 5)` builds a predicate from a key path and an operator instead of a closure. A module could then see which columns a filter reads without `reads()`, check it, and lower it to a query. Bench has no operator overloading, so the spelling would be a step such as `.filter(<column>, .atLeast, <value>)`, which reads less plainly than a lambda. Weigh it when key paths (design 2.7) are probed.

## Modules round 7: the prelude and qualified-only imports (round 9, modules7)

Two fresh data legs on `task-data-module2.md` again, with round 9 (the core as a prelude, by Ben's ruling; `use "<package>"` with no braces; `as` on types) and modules7 (`reads` on a stored function value; a worked example of typed names read back). Brief: `LEG-PROMPT-M7.md`. Files: `legs/modules7/`. Marks from `check-modules.sh`, which flagged nothing.

| Leg | Difficulty | GUESS / STRAIN | Lines | Round 6 |
|---|---|---|---|---|
| Sonnet | 3 | 13 / 2 | 403 + 31 | 4; 12 / 4; 416 + 36 |
| Haiku | 4 | 8 / 2 | 427 + 35 | 5; 6 / 3; 440 + 32 |

**The import rules are settled.** Neither leg guessed at a clash. Both wrote `use "stats"` with no braces and called `stats.sum`, `stats.mean`. Sonnet exported its own `sum`, `mean`, `min` and `max` from the module, where round 6's Sonnet had renamed them `sumOf` and `minOf` to dodge the core's: the prelude rule removed exactly the strain it was for. Both Programs import only the builders and functions they use.

**What is left is the module's internals, and both legs converged on the same answers.** Each grouped rows by a `[Col.Value?]` key and wrote a group column back into a row with `<row>[<c>] = <v>` for an untyped `<c>: Col`, and each marked both as guesses. Each wanted `int` among a column's listed types for a row count. The worked example was followed: both bound case fields by name, used `for (<k>, <f>) in <made>`, `.keys` and `reads(<f>, Col)`.

| Finding | Legs | Recommendation for the stage 2 spec |
|---|---|---|
| `<Name>.Value` assigned into a map by an untyped name, `<Name>.Value?` in a list, and a list of them as a map key | 2 | State all three as allowed: the value carries its type, as `m2[c] = m[c]` already does |
| `int` (or any type) in a kind's `T in` list | 2 | Say the list is the module's choice, and show one with `int` |
| A case field of existing names, `by: [Col]`, written `by: [<a>, <b>]` | Sonnet | Add the `[<Name>]` row to the Builders table (the design's 2.4 had it) |
| A generic function's `<T>` against an alias's per-entry `<T>` (`fn put<T>(<row>: inout Row, <c>: Col<T>, <v>: T)`) | Sonnet | Say they are the same `<T>` once a typed name fixes it, with one worked function |
| A union case field with a default; what an unlabeled one-field case binds | Sonnet | Defaults as a record's; a pattern binds it under any name: `.<case>(<local>)` |
| The paths `site(…)` takes, and who fills `Report.at` | Sonnet | List the path shapes; `describe` copies `at` itself (it is a plain record) |
| Two optionals with `unwrap(…, else:)`; `_` in a `for` pattern | Haiku | Allow both and say so |
| `[]` as the empty map in a field default | Sonnet | Already stated in bench.md; the legs missed it in a long line. Move it to its own line |
| Every cell read is optional | Haiku | No change (round 6's ruling) |

**Decision (main thread): the probe series stops here.** Seven rounds took difficulty from 5 to 3 (Sonnet) and the guesses are now about edge rules inside one module, each with one obvious answer that both legs chose alike. A further dry round would test wording, not design. The table above goes into the stage 2 spec when modules move into the kit, as stage 1's spec leaf does for the core ([the stage 1 plan](2026-12-04-bench-stage1-plan.md)). Passed over: a modules8 draft and a third data run; that would be right if the stage 2 spec work finds a rule with two plausible answers.
