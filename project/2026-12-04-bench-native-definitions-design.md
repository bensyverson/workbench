# Design: Programs, Dialects and Grammars in native Bench

*2026-12-04, session 43, leaf `0bsBsX`; folded in session 45 (leaf `5bzbgD`). Follows [the sketch](2026-12-04-bench-native-definitions-sketch.md), and Ben's direction recorded there: one language; the Dialect/Grammar split dissolves into one module; no stringly typed definitions; no inertia.*

> **Status (session 45).** This body now shows the current forms. Seven rounds of blind probes revised it, and the revision blocks that stood here are folded in. The core language is [round 9's draft](../scripts/bench-lang-trial/drafts/round9/bench.md) and the module reference is [modules7](../scripts/bench-lang-trial/drafts/modules7/modules.md). The probes' findings, in order: [round 1](2026-12-04-bench-modules-probe-round1-findings.md), [round 2](2026-12-04-bench-modules-probe-round2-findings.md), [rounds 3 to 7](2026-12-04-bench-round6-and-modules-probe-round3-findings.md). The probe series ended at round 7. Its last table of edge rules goes into the stage 2 spec. Stage 1 is planned in [the stage 1 plan](2026-12-04-bench-stage1-plan.md).
>
> **Status (session 48).** The stage 2 spec is now [kit/bench/MODULES.md](../kit/bench/MODULES.md): modules7 promoted with a rule id each, the round 7 edge table settled, and six rulings decided after promotion (its last section). The core language is [kit/bench/LANGUAGE.md](../kit/bench/LANGUAGE.md). Read those, not the drafts, for current rules.
>
> **Ben's rulings in session 44:** namespacing as in 2.12; **the core is a prelude** (your declarations and imports shadow its names, and `core.<name>` reaches them); **`if let` stays out** (optionals open by narrowing, which reaches map reads, and by `unwrap`).

## The short version

- **A package is Bench modules.** One `language` declaration names the root builder and holds the hooks (`check`, `describe`, `clock`, `init`, `step`, `text`). Everything `defineDialect`, `defineGrammar` and `defineRuntime` held becomes a type, a builder field, a function or a `file` constant. Views stay JavaScript: the declared UI exception.
- **A builder is a record whose fields are chain steps.** The field's type says how the step is called. A map field keyed by a `name` kind (`[OpName: Op]`) makes the step's first argument a new identifier, so `.op(a, …)` declares `a` and `.heard(a)` names it. That one rule replaces `name()`, `ref()`, namespaces and every string reference.
- **Two binding times, one rule.** Every top-level `let` is computed once, at build time, by the interpreter. A lambda in a Program is a run-time function: it may capture build-time values (folded in as constants) and `Param` values (read live), and nothing else. A builder value is the one record that may hold a function, and it is frozen once built.
- **Checks report every problem.** `check` returns a list of a union the package declares; `describe` turns a case into a message, a tip, a level and a site. Codes become union cases. (The sketch's `fails <Problem>` stops at the first problem, and today's checks report them all.)
- **Ports are the step's parameters**, and value outputs are state fields marked `out`. No port has a seam string.
- **Program-dependent types come from names.** A kind of name may carry a type (`name Col<T in f64, String, bool>`), and a map keyed by it gives each entry its key's type, so a lambda reads `<row>[<column>]` typed, with no string for a column.
- **Probed, not yet built.** Seven rounds of blind legs (Sonnet and Haiku; the FM synth, langplay and the data workbench) wrote modules and Programs from the reference. Stage 1 builds the core first (section 6).

## 1. What one module holds

```
bench 1

record <Rec> { <field>: <T>, <field>: f64 in <lo>...<hi> = <default>, <field>: <Name> }
name <Name>

pub builder <B> {
  <field>: <Rec>                 // a step: required, once
  <field>: [<Name>: <Rec>]       // a step that repeats; its first argument declares a <Name>
  <field>: [<Name> min 1]        // a step that repeats; each call names a declared <Name>
  <field>: [<Union>]             // each case is a step; one list, in the order called
  <field>: (<P>) -> <R>          // a step that takes a lambda: a slot
}

union <Problem> { <case>(<field>: <T>, at: Site), <case> }

pub language <B> {
  fn check(p: <B>) -> [<Problem>]
  fn describe(e: <Problem>) -> Report
  fn clock(p: <B>) -> Clock
  fn init(p: <B>) -> <State>
  fn step(st: inout <State>, p: <B>, <port>: [<Rec> max <n>])
  fn text(st: <State>, p: <B>) -> String
}
```

A Program, in its own file:

```
bench 1
use "<package>" { <B> }

pub let <program> = <B>()
  .<field>(<label>: <value>, …)
  .<field>(<new name>, <label>: <value>, …)
  .<field>(<name>)
```

The Program's name is the `let`'s name: no string opens a chain, and every builder value has `name: String`, that name. A file may hold several `pub let` Programs, and top-level `let`s and functions the chain uses. A top-level `param(…)` is a slider by itself, named by its `let`.

## 2. The pieces, and what each replaces

### 2.1 Types replace type strings (sketch item 1)

Records, enums, unions, lists with `max`, maps, vectors and optionals are the core language's. `struct({ … })`, `list(t, <max>)`, `opt(t)`, `enumOf([…])` and `"f64"` go. `vector(<dims>, "f64")` and `scalar("f64", { note })` become `vec2`/`vec3` and a one-field record (nominal by declaration, so it compares with itself only). Seam types are records: `Event<KeyPress>`, not `"Event<{ index: f64, on: bool, velocity: f64 }>"`.

**A seam is structural; everything else is nominal.** Two packages wire when their records have the same fields of the same types, as seams do today. Inside a module, a record is its name.

### 2.2 Names declared in the chain (item 2)

`name <Name>` declares a kind of name. A builder field keyed by the kind declares its names, most often a map: `op: [OpName: Op]`. Its step's first argument is a new identifier, unique in the Program (B002's rule), and in scope everywhere in the chain, before and after its declaration (today's `ref` resolves forward too). Anywhere else, a field or argument of type `OpName` takes a declared one, with a did-you-mean.

- **Reading by a name never fails.** `p.op[<n>]` with `<n>: OpName` gives an `Op`, not an `Op?`: every `OpName` has its entry, because only that map declares them. That is a guarantee today's `ctx.programs` gives with D037; here the type gives it.
- **A name is a value**: it can sit in a record, a list or the state, and compares with `==`. A JavaScript view sees its spelling.
- **The whole chain is one scope, nested builders' chains included:** a name declared inside a nested builder is usable everywhere in the Program. Names of different kinds may share a spelling; the type of the place decides which is meant. A name prints as the identifier the Program wrote, and `String(<n>)` gives that text.
- **A name may also be declared by a list field** (`[new <Name>]`, a name and nothing else) or by a union case's field typed `new <Name>`, so "exactly one map field" is the common case, not the rule.
- **Names that carry a type:** `name <Name><T in <T1>, <T2>, …>` (2.8 rule 6). `shared` lets a Program declare one name in several places with one type, as a column is in every table that has it.
- **Names a data file declares:** `name <Name> from <file constant>.<path>` (or from a `file` glob) makes the strings in a package file a kind of name. A Program picks a listed item by a bare identifier, a typo is refused at build time with the nearest, and `<n>.entry` is the item. In module code one is `<Name>.<id>`; from run-time text, `<Name>(<text>)` gives a `<Name>?`, and a name-typed field of an Event record is checked when it arrives.
- **A step with logic of its own** is an ordinary function whose parameter is marked `new`: `fn <step>(p: <B>, <n>: new <Name>, …) -> <B>`. A builder field's step is sugar for exactly such a function. This replaces a construct's build-time `state: { init, step, names }`.
- **Not yet designed:** `ref(ns, { use: "once" })` (each name used exactly once). It has one user; it waits for a second (backlog-style: a field modifier such as `[<Name>] each once`).

### 2.3 Labeled arguments (item 3)

A step whose item is a record takes its fields by label, and the record's defaults fill the rest: `.settings(sampleRate: 44100, voices: 2)`. A record or union case with one field takes it with no label: `.limit(24)`. A step that declares a name takes the name first, by position. A tuple item takes its parts by position: `mod: [(OpName, OpName, f64 in 0...8)]` is `.mod(m, a, 1)`. A union whose cases each hold one name of a different kind is written with the bare name, and the name's kind picks the case. Ordinary calls stay positional; labels are only for a record's fields, which is already how `<Name>(<field>: <v>)` makes one.

### 2.4 Builders (item 4)

| Field | The step | Today |
|---|---|---|
| `<f>: <T>` | required, once | `once: true, required: true` |
| `<f>: <T>?` or `<f>: <T> = <default>` | allowed once; works for every form below, a lambda field included (a default lambda) | `once: true` |
| `<f>: [<T>]`, limits inside the brackets: `[<T> min <n> max <m>]` | repeats; each call adds one item | `kind: "decl"`, `listOf(…, { min })` |
| `<f>: [<Name>: <T>]` | repeats; declares a name | `args: [name("<ns>"), …]` |
| `<f>: [new <Name>]` | repeats; declares a name and holds nothing else | `args: [name("<ns>")]` |
| `<f>: [<Union>]` | each case is a step of its own; every call goes into one list in the Program's order, for where order across step kinds matters (a table's steps) | ordered child constructs |
| `<f>: (<P>) -> <R>` | takes a lambda (`gpu (<P>) -> <R>` for one that must run on a GPU) | `lambda("<convention>")` |
| `<f>: <B2>`, `[<B2>]`, `[<Name>: <B2>]` | takes a nested chain, `<B2>()…` | a child construct |
| `<f>: Param<<T>>` | takes a `Param` (2.8) | the `params` slot |

A list field adds one item per call; there is no step that takes a whole list. The FM synth's `.phrase([…])` becomes `.note(…)` repeated. This keeps one rule and makes each item its own call, which is what an edit target and a diagnostic point at.

**The record is the builder value.** `check`, `init` and `step` read `p.<field>` as a typed record: a map field is a map in declaration order, a list field a list, an omitted optional `none` (tested with `!= none`, then used, a lambda field included). Every builder value has `name: String`. Today's three traps in record.md (a once slot's bare value, the empty child list, `record: "calls"`) cannot happen.

### 2.5 Checks report every problem (item 5)

```
union <Problem> { <case>(<field>: <T>, at: Site), <case> }
fn check(p: <B>) -> [<Problem>]
fn describe(e: <Problem>) -> Report
```

- `Report` is the kit's record: `{ level: Level = .error, message: String, tip: String? = none, at: Site? = none }`, with `Level` `.error` or `.warning`. A warning stops nothing, as `ctx.warn` does today.
- **The code is the case:** `FmProblem.selfModulation`. `wb help` finds it by that name, and docs link it. The letter-and-three-digits scheme stays for the kit's own codes.
- **`site(<path>)`** gives the place of a value read from the Program by a path rooted at `p`: `site(p.mod[<i>])`, `site(p.op[<n>].ratio)`. It is a path the checker can see, not a computed value, so it is refused on anything else. A problem with no site lands on the Program's `let`.
- **Why not `fails <Problem>`, as the sketch had it:** a failing function stops at its first failure, and the FM synth's check reports a cycle, a silent patch and three aliasing operators in one pass. `fails` stays the right tool for the run-time code a check calls.
- **`reads(<f>, <Name>)`** gives the names of a kind that a Program's lambda reads, in the order written, without running it. Only build-time code may call it. `check` uses it to refuse a lambda that reads a column before the step that makes it.
- In `describe`, a pattern binds a case's fields by name and may leave some out.
- Held Programs (`ctx.programs`) and their ports are read the same way once workbench files are Bench (section 6, stage 4).

### 2.6 Number ranges (item 6)

`f64 in <lo>...<hi>` and `int in <lo>...<hi>` are types: a number known to lie in the closed range. One declaration feeds the build-time check (B004 today), a slider's ends, a Grip's clamp, and the range proofs the GPU and the Game Boy need. `int` replaces `whole: true`.

- **A ranged number is still a number:** it goes anywhere its base type goes, with no conversion. The other way, into a ranged field, return, argument or `var`, a literal is checked where it is written, and a computed value needs `<x>.clamped()` (clamps to the place's range) or `<T>(<x>)` (traps when out of range, as `int(<x>)` does).
- **A range may stand in a function type**, `(f64 in <lo>...<hi>) -> f64 in <lo>...<hi>`; a lambda's result is checked as any return.
- **The spelling** `...` (Swift's closed range, beside the core's `..<`) held up in every probe round.
- Exclusive bounds (`above: 0`) wait for a user: none of the gallery's Grammars uses one with a reason the closed form cannot carry.

### 2.7 Key paths (item 7): designed, not probed

`<program>.op[<n>].ratio` is a typed path, `Path<f64>`, and the one spelling for an edit target (a Grip's or Control's `to`, a panel's `send`) and a diagnostic's `site`. It serializes to today's address, so the page's write-back is unchanged. It reaches the UI only when the UI declarations move (stage 3), so the probe leaves it out.

### 2.8 Binding time (item 8)

**Build time** is when a workbench builds: the interpreter evaluates every top-level `let` of every file (a Program's chain is one), every `file` constant, and every `check`. Anything pure in Bench may run then. There is no clock, no input and no random number.

**Run time** is the run: `init` once, then `step`, `text`, the value outputs and every lambda, many times.

The rules that join them:

1. **A top-level `let` may be any pure expression**, not only a literal: it is computed once, at build time. (The core draft limits constants to literals; this widens it, since the interpreter is the spec.)
2. **A builder value may hold functions**, in its function-typed fields, and it is the only record that may. It is frozen once built: at run time `p` is a constant, and a slot's lambda is called as `p.<field>(…)`. Today's `kernels.<slot>(…)`, kernel ids and `ctx.globals` go.
3. **A lambda in a Program captures the file's top-level `let`s, `Param`s and names, nothing else.** A captured `let` is folded in as a constant, so the lambda lowers to any target. A `Param` is read live (rule 4). It may call any function in scope: the limit is on what it captures. The limit is a Program's alone; a lambda inside a module's own functions reads whatever is in scope.
4. **A `Param<<T>>` is an id of a host-owned value**, the core's "to share something, store an id". `param(<value>, in: <lo>...<hi>)` makes one at build time; `<p>.value` reads it now, in a lambda or in `step`. A slider, a wire or the timeline changes it. This replaces `$`, `params: { object, name }`, `environment()`'s objects, `ctx.params` and `record.params.<n>.value` (whose silent staleness API.md warns about).
5. **A slot's lambda is a pure function.** What it changes, it returns: the next particle, `none` to destroy one, a contribution to add to a total. A random number comes in as an argument. This replaces `spaces`, `may` and effects.md's list, and it follows from values-only: the core already forbids a lambda assigning anything outside itself.
6. **Program-dependent types come from names, not generated fields.** Today `environment(program)` adds members per declaration (a column per `.column(…)`, a state field per Program field). A declared name already carries the declaration, so a lambda reads `<row>[<column>]`. **A kind lists its types**, `name Col<T in f64, String, bool>`: a closed list, not a trait, so the core still has no constraints. The field that declares a name fixes its type, or a lambda's result type does (`[Col<T>: (<Row>) -> <T>]`). In `[Col<T>: <T>]` each entry's value has its own key's type, so a row is `type Row = [Col<T>: T]`. A read by a typed name `Col<f64>` is an `f64?`; a read by any `Col` is a `Col.Value?`, which compares (values of different types by the order listed), prints, keys a map and copies into another row. A key and its value that come out together keep their shared type, so `for (<c>, <f>) in <p>.<field> { <row>[<c>] = <f>(<x>) }` checks. Generic functions (unconstrained, round 6) serve the rest, and inside one over a kind's names a `<T>` may also use `<`. This answered the generics ruling's first need with the data workbench (rounds 3 to 7).
7. **Tiers are targets.** The CPU tier's freedoms (`while`, recursion, growable lists) are the core language's. A slot that must lower to the GPU says so in its type, `gpu (<P>) -> <R>`, and its lambda is held to the GPU's subset (bounded loops, lists with `max`, no recursion), as `tier` and `targets` hold it today.

### 2.9 Files

`file <name>: <T> = "<path>"` is a build-time constant read from a package file. A `String` is the text; any other type is JSON decoded into `<T>`, and a mismatch is a load diagnostic naming the path. `file <name>: [String: <T>] = "<dir>/*.<ext>"` reads every matching file, keyed by its name without the extension. A JSON key that is missing reads as `none` or the field's default, and anywhere else is a load error naming the file and path. `ctx.files` goes: a file is a constant every function may read, `check` included (`iv5Apm` item 6 asked for that). A file or a glob may also declare a kind of name (2.2).

### 2.10 Ports

- **The step's parameters are the ports**, matched by name. `<port>: [<Rec> max <n>]` is an Event input, reliable, with its per-step max (today's `events.in`); `[<Rec> last <n>]` keeps only the latest (`keepLast`). `<port>: <T>` is a value input; `= <default>` makes it optional.
- **Separate Event inputs share no order.** One list of a union merges them: `<port>: [<Union> max <n>]` declares one Event input per case, named by the case, delivered in the one order they were sent, with `<n>` the most per step for all its cases together. Langplay sorts six inputs by `$T` by hand today; this makes that the kit's job.
- **An Event output** is an `inout [<Rec> max <n>]` parameter after `st`. It arrives empty each step.
- **A value output** is a state field marked `out`: `out <port>: <T>`, or `out <port> = <path>` to read a path in the state with no copy. Every value output in the gallery today is `from: "<state field>"`.
- `t: Time` (`t.now`, `t.dt`) and `rng: inout Rng` are matched by type. A note is the parameter's or field's `///` doc comment.

### 2.11 The language block

`language <B> { … }` names the root builder and holds the hooks. Only the six names are allowed in it, each with its signature (a misspelled one is refused with the nearest), so a typo cannot quietly leave a hook out. Every hook is optional except that `step` needs `init`, and `init`'s return type is the run's state (today's Dialect `state`, which `text` and the views read). `text` and the views get the Program `p` as well as the state, so the state holds only what running changes. A language with none is a Program of data, as an FM patch is to the composer.

### 2.12 Namespacing

Agreed with Ben and probed in rounds 6 and 7. Any declaration (type, function, name kind, builder) is qualified by its package's name, `<package>.<X>`. `use "<package>" { <X> as <Y> }` renames on import, a type as well as a function, and `use "<package>"` with no braces brings nothing in bare, so every export is `<package>.<X>`. **The core is a prelude** (Ben's ruling): your declarations and imports shadow its names, and `core.<name>` reaches them. A clash between two packages, or a package and your own declaration, is refused until it is settled one of those two ways, never by import order. Names a Program declares stay per Program and per kind (a kind is its module's type), and ports stay structural. A workbench file names another package's Program as `<package>.<program>` (stage 4).

## 3. The mapping

| Today | In a module |
|---|---|
| `defineDialect` `name` | the `language`'s builder name |
| `types`, `state`, `struct`, `list`, `opt`, `enumOf`, type strings | records, enums, unions, lists, optionals; the state is `init`'s return type |
| `objects`, `globals`, `intrinsics`, `library` | functions in scope by `use`; intrinsics with `ref` and `spell` become the kit's own Bench standard library |
| `spaces`, `may`, effects | a lambda is pure; its effects are its return value (2.8 rule 5) |
| `slots` (conventions), convention functions | function-typed builder fields; a type that depends on the Program comes from its names (2.8 rule 6) |
| `numberType`, `targets`, `tier` | Bench's own number types; `gpu` on a slot's type |
| `params`, `environment`, `$` | `Param<<T>>` and typed names |
| `text` | `language.text` |
| `ports`, seam strings, `delivery` | step parameters and `out` state fields (2.10) |
| `files`, `ctx.files` | `file` constants (2.9) |
| `defineGrammar` `root`, `constructs`, `opens` | `language <B>`, builders, the Program's `let` name |
| `slots`: `once`, `required`, `as`, `args`, `rest`, `opt` | field forms (2.4); `as` goes, since the field's name is the record key |
| `name`, `ref`, namespaces, `within` | `name` kinds and map fields (2.2) |
| `data` shapes, `min`/`max`/`whole`, `listOf { min }` | types, ranges, `min <n>` |
| named `shapes`, trees, `depth` | recursive records (the core allows them); `depth` not carried over until a user needs it |
| `check`, `ctx.error`, `ctx.warn`, codes | `check`, `describe`, `Report`, union cases (2.5) |
| a construct's build-time `state` | functions with `new` parameters (2.2) |
| `rejected` | not carried over: the did-you-mean on an unknown step covers its common use; a word that needs its own message is an open question |
| `program()`, `handle()`, `ctx.programs` | stage 4: workbench files in Bench, a held Program as a typed field |
| `defineRuntime` `clock`, `init`, `step`, `events` | `language` hooks; `events` maxes on the step's parameters |
| `kernels`, `ctx.globals` | `p.<field>(…)` (2.8 rule 2) |
| `defineUI` | stage 3; its view files stay JavaScript |

## 4. The FM synth

The sketch's version, with the decisions above. Abridged; the probe legs wrote it whole (`scripts/bench-lang-trial/legs/modules1`).

```
bench 1
use "render.bench" { lengthOf }

record Settings { sampleRate: int in 8000...96000 = 44100, voices: int in 1...16 = 6, gain: f64 in 0...1 = 0.45, … }
record Env  { attack: f64 in 0...10, decay: f64 in 0...10, sustain: f64 in 0...1, release: f64 in 0...10 }
record Op   { ratio: f64 in 0...24, level: f64 in 0...8, feedback: f64 in 0...4 = 0, env: EnvName }
record Note { note: f64 in 0...127, velocity: f64 in 0...1, start: f64 in 0...60, duration: f64 in 0...60 }
name EnvName
name OpName

pub builder Fm {
  settings: Settings
  env: [EnvName: Env]
  op: [OpName: Op max 8]
  mod: [(OpName, OpName, f64 in 0...8)]
  heard: [OpName min 1]
  note: [Note min 1]
}

union FmProblem { selfModulation(op: OpName, at: Site), cycle, silent, aliases(op: OpName, hz: f64, at: Site) }
```

```
bench 1
use "fm" { Fm }

pub let bass = Fm()
  .settings(voices: 2)
  .env(pluck, attack: 0.002, decay: 0.4, sustain: 0.5, release: 0.15)
  .op(a, ratio: 1, level: 1, env: pluck)
  .mod(m, a, 1)          // refused: m is not declared (did you mean a?)
  .heard(a)
  .note(note: 36, velocity: 0.9, start: 0, duration: 0.4)
```

## 5. What is decided

Decided here, each a refinement of Ben's direction, with what was passed over:

| Call | Passed over | When the other would be right |
|---|---|---|
| A name kind is declared by the field keyed by it (a map, `[new <Name>]` or a case's `new` field); `shared` lets one name be declared in several places | a `names <Kind>` modifier on a list field (the sketch) | if a name must be declared by an expression, not a field |
| Checks return a list; `describe` gives the text | `fails <Problem>` (the sketch) | if a check should stop at its first problem |
| A list field's step adds one item | a step that takes a whole list | if presets with long lists (a phrase) read worse as calls; no leg asked for one |
| Ports are the step's parameters | a separate `ports` block | if a port's note or delivery needs more than a doc comment and a word |
| Value outputs are `out` state fields | functions of the state | if an output must compute, not read |
| A `Param` is a live id read by `.value` | a parameter the kit fills by name | if `.value` reads as noise in the probe |
| The hooks live in a `language` block | top-level functions found by name | if the block reads as ceremony |
| The Program's name is its `let` | a string argument, `Fm("bass")` | if a name must be computed |

| A kind lists its types; an any-typed read is a `<Name>.Value` that orders and keys a map | only `==` on any-typed reads; a `match` on the type in every module | if a module must never treat columns generically |
| Generic functions only: no generic records, no constraints | traits or protocols; generic records | if a port needs a generic container type |
| Builder union fields keep the order across steps | one field per step kind | never for pipelines; fine for unordered parts |
| The core is a prelude (Ben) | refuse every clash, the core's included | if Ben wants the core's names fixed in every file |

What the probe showed: blind legs wrote modules for the FM synth, langplay and the data workbench with no guess left at the field forms, names, labeled arguments, ranges, ports, `Param`, files or namespacing. The last round's guesses were edge rules inside one module, which both legs answered alike (the round 7 findings).

## 6. Migration, and the end of the JavaScript path

LoadHigh's lesson (`../loadhigh/project/2026-11-20-python-spike-audit.md`): two front ends only with a written retirement criterion and a shadow comparison, and nothing temporary in the hook or fixture generation.

1. **Stage 0 (done):** this design and the probe.
2. **Stage 1:** the core language's parser, checker and reference interpreter, from round 9 of the draft promoted into the kit; [the stage 1 plan](2026-12-04-bench-stage1-plan.md). **It does not lower to kit/ir:** [the lowering spike](2026-12-04-bench-lowering-spike.md) found kit/ir's nodes mean JavaScript, and recommends Bench's own core IR (stage 1b, a design pass with Ben first). Lambdas in JavaScript Programs keep working.
3. **Stage 2:** modules (types, names, builders, `language`, ports, files, `Param`). A Bench package builds the same record and runs on the same scheduler as a JavaScript one. A fixer rewrites the gallery's JavaScript-chain Programs, which are mostly mechanical; porting each Dialect, Grammar and runtime is real work, one package at a time, each compared in shadow mode: the same examples, the same record, the same state hash at every step of a seeded run.
4. **Stage 3:** UI declarations (Controls, Grips, tiles, views' file names) in the module, with key paths. View files stay JavaScript.
5. **Stage 4:** workbench files in Bench: the kit's own composition builder is a Bench builder, with held Programs and handles as typed fields.

**The JavaScript DSL path is deleted** (`defineDialect`, `defineGrammar`, `defineRuntime` and their JS Program builders) when every package in `examples/` and every kit test fixture is a Bench module, and the shadow comparison has been green for all of them for one full session. Until then neither front end gets a feature the other lacks.

## 7. Open

- **The stage 2 spec** takes the round 7 findings' table of edge rules (`<Name>.Value` assignment and keys, any type in a kind's list, a `[<Name>]` case field, a generic `<T>` against an alias's per-entry `<T>`, case-field defaults, `site` path shapes).
- **Filters as values** (Ben's pointer, after Vapor's Fluent): weigh when key paths (2.7) are probed.
- **`ref(ns, { use: "once" })`** waits for a second user (2.2).
- **The views stay JavaScript** here, but AGENTS.md rules that a renderer is computation and may not be JS; how a view's render lowers is open (job `liDGLz`).
