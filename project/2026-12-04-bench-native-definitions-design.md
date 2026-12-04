# Design: Programs, Dialects and Grammars in native Bench

*2026-12-04, session 43, leaf `0bsBsX`. Follows [the sketch](2026-12-04-bench-native-definitions-sketch.md), and Ben's direction recorded there: one language; the Dialect/Grammar split dissolves into one module; no stringly typed definitions; no inertia. The core language is [round 4's draft](../scripts/bench-lang-trial/drafts/round4/bench.md). The blind probe of this design: [the module reference](../scripts/bench-lang-trial/drafts/modules1/modules.md) and its findings (to come).*

> **Revised after round 1 of the probe** (same day, [findings](2026-12-04-bench-modules-probe-round1-findings.md)). These override the sections below where they differ:
> - Every builder value has `name: String`, its `let`'s name (2.4).
> - `text` and the views get the Program `p` as well as the state, so the state holds only what running changes (2.11).
> - **Names a data file declares:** `name <Name> from <file constant>.<path>` (2.2, 2.9). A Program picks a listed item by a bare name, so a data id is no longer a string.
> - Every field form applies to every type, so a lambda field may be optional or take a default lambda (2.4).
> - A name prints as its identifier, and `String(<n>)` converts it.
> - A ranged number is a subtype of its base type (2.6).
> - Separate event inputs share no order; a merged union input does, with one max for all its cases (2.10).
> - The kit's names in scope without `use` are listed: `Report`, `Level`, `Site`, `Clock`, `Time`, `Rng`, `Param`, `site`, `param`.
>
> **Revised after round 2** ([findings](2026-12-04-bench-modules-probe-round2-findings.md)); the current reference is [modules3](../scripts/bench-lang-trial/drafts/modules3/modules.md):
> - **Limits go inside the brackets**, as in the core: `[<T> min <n>]`, `[<Name>: <T> max <n>]`, `[<Rec> max <n>]` on a port. The `] max <n>` spellings below are the old form.
> - A data file's name in module code is `<Name>.<id>` (or `.<id>`); `<Name>(<text>)` gives a `<Name>?`; a name-typed field of an Event record is checked on arrival.
> - `out <port> = <path>` is a value output that reads a path in the state, with no copy.
> - Ranges may stand in function types; a lambda's result is checked as any return.
> - A Program's lambdas are limited (2.8 rule 3); a module's own lambdas read whatever is in scope.

> **Namespacing, agreed with Ben** (session 44): any declaration (type, function, name kind, builder) is qualified by its package's name, `<package>.<X>`; `use "<package>" { <X> as <Y> }` renames on import; a clash is refused until it is settled one of those two ways, never by import order. Names a Program declares stay per Program and per kind (a kind is its module's type), names of different kinds may share a spelling, and ports stay structural. A workbench file names another package's Program as `<package>.<program>` (stage 4). It went into modules6 and was probed by two legs (session 44).
>
> **Ruled by Ben** (session 44): **the core is a prelude**, so your own declarations and imports shadow its names and `core.<name>` reaches the core's. A clash between two packages, or between a package and your own declaration, stays refused. **`if let` stays out:** optionals open by narrowing, which now reaches map reads, and by `unwrap`.

## The short version

- **A package is Bench modules.** One `language` declaration names the root builder and holds the hooks (`check`, `describe`, `clock`, `init`, `step`, `text`). Everything `defineDialect`, `defineGrammar` and `defineRuntime` held becomes a type, a builder field, a function or a `file` constant. Views stay JavaScript: the declared UI exception.
- **A builder is a record whose fields are chain steps.** The field's type says how the step is called. A map field keyed by a `name` kind (`[OpName: Op]`) makes the step's first argument a new identifier, so `.op(a, …)` declares `a` and `.heard(a)` names it. That one rule replaces `name()`, `ref()`, namespaces and every string reference.
- **Two binding times, one rule.** Every top-level `let` is computed once, at build time, by the interpreter. A lambda in a Program is a run-time function: it may capture build-time values (folded in as constants) and `Param` values (read live), and nothing else. A builder value is the one record that may hold a function, and it is frozen once built.
- **Checks report every problem.** `check` returns a list of a union the package declares; `describe` turns a case into a message, a tip, a level and a site. Codes become union cases. (The sketch's `fails <Problem>` stops at the first problem, and today's checks report them all.)
- **Ports are the step's parameters**, and value outputs are state fields marked `out`. No port has a seam string.
- **Probe first.** Four blind legs (Sonnet and Haiku, two tasks: the FM synth with one lambda and one param added, and langplay as the non-game leg) write a module and a Program from a one-page reference. Nothing is built before their findings.

## 1. What one module holds

```
bench 1

record <Rec> { <field>: <T>, <field>: f64 in <lo>...<hi> = <default>, <field>: <Name> }
name <Name>

pub builder <B> {
  <field>: <Rec>                 // a step: required, once
  <field>: [<Name>: <Rec>]       // a step that repeats; its first argument declares a <Name>
  <field>: [<Name>] min 1        // a step that repeats; each call names a declared <Name>
  <field>: (<P>) -> <R>          // a step that takes a lambda: a slot
}

union <Problem> { <case>(<field>: <T>, at: Site), <case> }

pub language <B> {
  fn check(p: <B>) -> [<Problem>]
  fn describe(e: <Problem>) -> Report
  fn clock(p: <B>) -> Clock
  fn init(p: <B>) -> <State>
  fn step(st: inout <State>, p: <B>, <port>: [<Rec>] max <n>)
  fn text(st: <State>) -> String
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

The Program's name is the `let`'s name: no string opens a chain. A file may hold several `pub let` Programs.

## 2. The pieces, and what each replaces

### 2.1 Types replace type strings (sketch item 1)

Records, enums, unions, lists with `max`, maps, vectors and optionals are the core language's. `struct({ … })`, `list(t, <max>)`, `opt(t)`, `enumOf([…])` and `"f64"` go. `vector(<dims>, "f64")` and `scalar("f64", { note })` become `vec2`/`vec3` and a one-field record (nominal by declaration, so it compares with itself only). Seam types are records: `Event<KeyPress>`, not `"Event<{ index: f64, on: bool, velocity: f64 }>"`.

**A seam is structural; everything else is nominal.** Two packages wire when their records have the same fields of the same types, as seams do today. Inside a module, a record is its name.

### 2.2 Names declared in the chain (item 2)

`name <Name>` declares a kind of name. Exactly one builder field declares names of a kind, as a map keyed by it: `op: [OpName: Op]`. Its step's first argument is a new identifier, unique in the Program (B002's rule), and in scope everywhere in the chain, before and after its declaration (today's `ref` resolves forward too). Anywhere else, a field or argument of type `OpName` takes a declared one, with a did-you-mean.

- **Reading by a name never fails.** `p.op[<n>]` with `<n>: OpName` gives an `Op`, not an `Op?`: every `OpName` has its entry, because only that map declares them. That is a guarantee today's `ctx.programs` gives with D037; here the type gives it.
- **A name is a value**: it can sit in a record, a list or the state, and compares with `==`. A JavaScript view sees its spelling.
- **Names in a nested chain** (a field whose type is another builder) are scoped to that chain, as `name(ns, { within })` is today, unless the kind is declared by an outer builder.
- **A step with logic of its own** is an ordinary function whose parameter is marked `new`: `fn <step>(p: <B>, <n>: new <Name>, …) -> <B>`. A builder field's step is sugar for exactly such a function. This replaces a construct's build-time `state: { init, step, names }`.
- **Not yet designed:** `ref(ns, { use: "once" })` (each name used exactly once). It has one user; it waits for a second (backlog-style: a field modifier such as `[<Name>] each once`).

### 2.3 Labeled arguments (item 3)

A step whose item is a record takes its fields by label, and the record's defaults fill the rest: `.settings(sampleRate: 44100, voices: 2)`. A step that declares a name takes the name first, by position. A tuple item takes its parts by position: `mod: [(OpName, OpName, f64 in 0...8)]` is `.mod(m, a, 1)`. Ordinary calls stay positional; labels are only for a record's fields, which is already how `<Name>(<field>: <v>)` makes one.

### 2.4 Builders (item 4)

| Field | The step | Today |
|---|---|---|
| `<f>: <T>` | required, once | `once: true, required: true` |
| `<f>: <T>?` or `<f>: <T> = <default>` | allowed once | `once: true` |
| `<f>: [<T>]`, with `min <n>` / `max <n>` | repeats; each call adds one item | `kind: "decl"`, `listOf(…, { min })` |
| `<f>: [<Name>: <T>]` | repeats; declares a name | `args: [name("<ns>"), …]` |
| `<f>: (<P>) -> <R>` | takes a lambda | `lambda("<convention>")` |
| `<f>: <B2>`, `[<B2>]`, `[<Name>: <B2>]` | takes a nested chain, `<B2>()…` | a child construct |
| `<f>: Param<<T>>` | takes a `Param` (2.8) | the `params` slot |

A list field adds one item per call; there is no step that takes a whole list. The FM synth's `.phrase([…])` becomes `.note(…)` repeated. This keeps one rule and makes each item its own call, which is what an edit target and a diagnostic point at.

**The record is the builder value.** `check`, `init` and `step` read `p.<field>` as a typed record: a map field is a map in declaration order, a list field a list, an omitted optional `none`. Today's three traps in record.md (a once slot's bare value, the empty child list, `record: "calls"`) cannot happen.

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
- Held Programs (`ctx.programs`) and their ports are read the same way once workbench files are Bench (section 6, stage 4).

### 2.6 Number ranges (item 6)

`f64 in <lo>...<hi>` and `int in <lo>...<hi>` are types: a number known to lie in the closed range. One declaration feeds the build-time check (B004 today), a slider's ends, a Grip's clamp, and the range proofs the GPU and the Game Boy need. `int` replaces `whole: true`.

- **A literal is checked where it is written.** A value computed at run time goes into a ranged field through `<x>.clamped()` (clamps), or `<T>(<x>)` (traps when out of range, as `int(<x>)` does).
- **The spelling** (`...`, Swift's closed range, beside the core's `..<`) is one of the probe's questions.
- Exclusive bounds (`above: 0`) wait for a user: none of the gallery's Grammars uses one with a reason the closed form cannot carry.

### 2.7 Key paths (item 7): designed, not probed

`<program>.op[<n>].ratio` is a typed path, `Path<f64>`, and the one spelling for an edit target (a Grip's or Control's `to`, a panel's `send`) and a diagnostic's `site`. It serializes to today's address, so the page's write-back is unchanged. It reaches the UI only when the UI declarations move (stage 3), so the probe leaves it out.

### 2.8 Binding time (item 8)

**Build time** is when a workbench builds: the interpreter evaluates every top-level `let` of every file (a Program's chain is one), every `file` constant, and every `check`. Anything pure in Bench may run then. There is no clock, no input and no random number.

**Run time** is the run: `init` once, then `step`, `text`, the value outputs and every lambda, many times.

The rules that join them:

1. **A top-level `let` may be any pure expression**, not only a literal: it is computed once, at build time. (The core draft limits constants to literals; this widens it, since the interpreter is the spec.)
2. **A builder value may hold functions**, in its function-typed fields, and it is the only record that may. It is frozen once built: at run time `p` is a constant, and a slot's lambda is called as `p.<field>(…)`. Today's `kernels.<slot>(…)`, kernel ids and `ctx.globals` go.
3. **A lambda in a Program captures build-time values and `Param`s, nothing else.** A captured `let` is folded in as a constant, so the lambda lowers to any target. A `Param` is read live (rule 4).
4. **A `Param<<T>>` is an id of a host-owned value**, the core's "to share something, store an id". `param(<value>, in: <lo>...<hi>)` makes one at build time; `<p>.value` reads it now, in a lambda or in `step`. A slider, a wire or the timeline changes it. This replaces `$`, `params: { object, name }`, `environment()`'s objects, `ctx.params` and `record.params.<n>.value` (whose silent staleness API.md warns about).
5. **A slot's lambda is a pure function.** What it changes, it returns: the next particle, `none` to destroy one, a contribution to add to a total. A random number comes in as an argument. This replaces `spaces`, `may` and effects.md's list, and it follows from values-only: the core already forbids a lambda assigning anything outside itself.
6. **Program-dependent types come from names, not generated fields.** Today `environment(program)` adds members per declaration (a column per `.column(…)`, a state field per Program field). A declared name already carries the declaration, so a lambda reads `<row>[<column>]`. A name whose entry has its own value type (`Column<f64>`) needs a generic; that is the generics ruling's "first need" (foundations call 4), and it arrives with the data workbench, not in the probe.
7. **Tiers are targets.** The CPU tier's freedoms (`while`, recursion, growable lists) are the core language's. A slot that must lower to the GPU says so in its type, `gpu (<P>) -> <R>`, and its lambda is held to the GPU's subset (bounded loops, lists with `max`, no recursion), as `tier` and `targets` hold it today.

### 2.9 Files

`file <name>: <T> = "<path>"` is a build-time constant read from a package file. A `String` is the text; any other type is JSON decoded into `<T>`, and a mismatch is a load diagnostic naming the path. `file <name>: [String: <T>] = "<dir>/*.<ext>"` reads every matching file, keyed by its name without the extension. `ctx.files` goes: a file is a constant every function may read, `check` included (`iv5Apm` item 6 asked for that).

### 2.10 Ports

- **The step's parameters are the ports**, matched by name. `<port>: [<Rec>] max <n>` is an Event input, reliable, with its per-step max (today's `events.in`); `last <n>` in place of `max <n>` keeps only the latest (`keepLast`). `<port>: <T>` is a value input; `= <default>` makes it optional.
- **One list of a union merges inputs:** `<port>: [<Union>] max <n>` declares one Event input per case, named by the case, delivered in the order they were sent. Langplay sorts six inputs by `$T` by hand today; this makes that the kit's job.
- **An Event output** is an `inout [<Rec> max <n>]` parameter after `st`. It arrives empty each step.
- **A value output** is a state field marked `out`: `out <port>: <T>`. Every value output in the gallery today is `from: "<state field>"`.
- `t: Time` (`t.now`, `t.dt`) and `rng: inout Rng` are matched by type. A note is the parameter's or field's `///` doc comment.

### 2.11 The language block

`language <B> { … }` names the root builder and holds the hooks. Only the six names are allowed in it, each with its signature (a misspelled one is refused with the nearest), so a typo cannot quietly leave a hook out. Every hook is optional except that `step` needs `init`, and `init`'s return type is the run's state (today's Dialect `state`, which `text` and the views read). A language with none is a Program of data, as an FM patch is to the composer.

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

## 4. The FM synth, as the probe will ask for it

The sketch's version, with the decisions above. Abridged: the probe writes it whole.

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
  op: [OpName: Op] max 8
  mod: [(OpName, OpName, f64 in 0...8)]
  heard: [OpName] min 1
  note: [Note] min 1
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

## 5. What is decided, and what the probe decides

Decided here, each a refinement of Ben's direction, with what was passed over:

| Call | Passed over | When the other would be right |
|---|---|---|
| A name kind is declared by one map field | a `names <Kind>` modifier on a list field (the sketch) | if a kind must be declared by two different steps |
| Checks return a list; `describe` gives the text | `fails <Problem>` (the sketch) | if a check should stop at its first problem |
| A list field's step adds one item | a step that takes a whole list | if presets with long lists (a phrase) read worse as calls; the probe will show |
| Ports are the step's parameters | a separate `ports` block | if a port's note or delivery needs more than a doc comment and a word |
| Value outputs are `out` state fields | functions of the state | if an output must compute, not read |
| A `Param` is a live id read by `.value` | a parameter the kit fills by name | if `.value` reads as noise in the probe |
| The hooks live in a `language` block | top-level functions found by name | if the block reads as ceremony |
| The Program's name is its `let` | a string argument, `Fm("bass")` | if a name must be computed |

The probe decides: whether a blind leg writes a module without guessing at the builder field forms, names, labeled arguments, ranges (`...`), `site`, the step's ports, `Param`, files, and the merged-union input; and how much of the reference the legs needed.

## 6. Migration, and the end of the JavaScript path

LoadHigh's lesson (`../loadhigh/project/2026-11-20-python-spike-audit.md`): two front ends only with a written retirement criterion and a shadow comparison, and nothing temporary in the hook or fixture generation.

1. **Stage 0 (now):** this design and the probe.
2. **Stage 1:** the core language's parser and checker (round 5 of the draft first), lowering to the kit's IR. Lambdas in JavaScript Programs keep working.
3. **Stage 2:** modules (types, names, builders, `language`, ports, files, `Param`). A Bench package builds the same record and runs on the same scheduler as a JavaScript one. A fixer rewrites the gallery's JavaScript-chain Programs, which are mostly mechanical; porting each Dialect, Grammar and runtime is real work, one package at a time, each compared in shadow mode: the same examples, the same record, the same state hash at every step of a seeded run.
4. **Stage 3:** UI declarations (Controls, Grips, tiles, views' file names) in the module, with key paths. View files stay JavaScript.
5. **Stage 4:** workbench files in Bench: the kit's own composition builder is a Bench builder, with held Programs and handles as typed fields.

**The JavaScript DSL path is deleted** (`defineDialect`, `defineGrammar`, `defineRuntime` and their JS Program builders) when every package in `examples/` and every kit test fixture is a Bench module, and the shadow comparison has been green for all of them for one full session. Until then neither front end gets a feature the other lacks.

## 7. Open

- **The probe's findings** reshape sections 2.2 to 2.11 before any stage 2 code.
- **Round 5 of the core draft** (`m6U61N`) folds in whatever the probe finds in the core (labeled arguments, top-level `let`s computed at build time, ranges).
- **Generics** at their first need, the data workbench's `Column<T>` (2.8 rule 6).
- **A third probe** with a lambda-heavy, Program-dependent language (the data workbench or the sequencer) before stage 2 freezes builders.
