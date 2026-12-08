# The Definition API

> **Retired: this page describes the JavaScript kit, which the Bench language and the Rust core replace.** To build a workbench, read `guide/SKILL.md` and `guide/start.md` at the repo root instead.

Two calls define a language. `defineDialect` says what it **means**: types, the operations a lambda may call, and how each kind of lambda is called. `defineGrammar` says how a Program is **written**: the builder methods and their arguments. The functions passed into a Program (`(<row>) => <row>.<field> * 2`) are **Runtime Lambdas**: the kit never calls them. It reads their source, type-checks it against the Dialect, and compiles it.

**Reading the snippets.** A word in angle brackets is a name or number you choose, with the rule for choosing it beside it: `<field>`, `<frame>`, `<part>`, `<slot>`, `<max>`. A digit tells two of a kind apart (`<frame1>`, `<frame2>`), and `<…>` stands for text or code you write. Everything outside angle brackets is literal: the kit's keys, handles, functions and seam spellings, and all punctuation. Don't type the angle brackets, and don't reuse a name from a snippet unless your spec says it.

Import only from `"kit/define"` (anything else is D011): `defineDialect defineGrammar defineUI defineTool isTool vector scalar exact tolerance list opt struct union enumOf object name ref data lambda rest oneOf recordOf listOf program handle seamProblem defineRuntime didYouMean DefinitionError BuildError`.

The topic pages in [docs/](docs/) hold the detail; each line below that points to one says when to read it.

## Types

A type is a string: `"f64" "f32" "bool" "str" "null" "void" "sampler"` (a handle onto an image, only passed to a call; see kit/ir), a declared vector, scalar or object, or one capital letter (a type variable in an intrinsic). Compound: `list(t, <max>)` (`list(t)` with no max only in a Dialect's `state`; `<max>` is the most items your spec allows), `opt(t)`, `struct({ <field>: "f64" }, { optional: ["<field>"] })`, `union(a, b)`, `enumOf(["<a>", "<b>"])`, `object(label, members)`. **There is no integer type.** A lambda reads a struct's optional key as possibly empty: `<value>.<key> ?? <default>`, or `const <name> = <value>.<key>;` and check `<name> != null`.

## `defineDialect`

```js
export const <dialect> = defineDialect({
  name: "<name>",                                // required: your language's name
  numberType: "f64",                             // required with `slots`: the type of a bare number literal
  types: {
    <vec>: vector(<dims>, "f64"),                // built in a lambda as <vec>(x, y); read .x .y; nominal. <dims>: how many components your spec needs
    <unit>: scalar("f64", { note: "<what it measures>" }),  // nominal: compares with itself only, no arithmetic
  },
  spaces: { <space>: { pure: true } },           // required with `slots`: where lambdas run (docs/effects.md for the other kind)
  objects: {                                     // handles a lambda reads members from
    Math: { label: "Math", members: {
      min: { fn: { params: ["f64", "f64"], rest: "f64", returns: "f64" } },
    } },
    <Params>: { label: "the params ($)", members: {} },   // filled per Program by environment()
  },
  globals: { Math: "Math", $: "<Params>" },      // free names every lambda may use; even Math must be declared
  intrinsics: {                                  // functions a lambda calls by name
    <fn>: { params: ["<type1>", "<type2>"], returns: "<type>",
            ref: (<a>, <b>) => <plain JS>,       // required: the meaning, in plain JS
            spell: { js: { call: "<fn>($0, $1)", prelude: "const <fn> = (<a>, <b>) => <plain JS>;" } } },
  },
  library: { <fn>: { fn: "(<a>) => <body>" } },  // operations written as lambda source
  targets: { js: { accepts: "*", compare: exact() } },   // required with `slots`; every accepting target spells every intrinsic
  slots: {                                       // the calling convention of each kind of lambda; none, no lambdas
    <slot>: { params: ["<type1>", "<type2>"], returns: "<type>", space: "<space>" },
    <heavySlot>: { params: ["<type>"], returns: list("<type>", <max>), space: "<space>", tier: "cpu" },   // the CPU tier (below)
    <slot2>: (ref, program, state) => ({ params: [object(`a row of ${ref.on}`, state.<members>)], returns: "infer", space: "<space>" }),
  },
  params: { object: "<Params>", name: "$" },     // which object lambdas read the Program's params through
  environment(program) {                         // what one Program adds; runs before any lambda is lowered
    const members = {};
    for (const n of Object.keys(program.params ?? {})) members[n] = "f64";
    return { objects: { <Params>: { members } }, state: { <decl>: "<type>" } };   // state: optional, one field per declaration (below)
  },
  state: { <field>: "<type>" },                  // optional: the run's state, what text(state) is handed
  text(state) { … },                             // required with `slots` or `state`: your host's screen as characters, for a model
});
```

- **A language with no lambdas and no run is `defineDialect({ name: "<name>" })`.** Declare no `slots` (`slots: {}` is the same as leaving it out) and `numberType`, `spaces`, `targets` and `text` may go too: its `numberType` is `"f64"`, and its `text` is `""` (it has no screen and no state; its Program, as written, is what a model reads). A `lambda(<convention>)` argument in its Grammar is then D009, since no convention exists. Declaring any `slots` makes `numberType`, `spaces`, `targets` and `text` required again (D001, D020); declaring a `state` makes only `text` required (D020).
- **`types` declares each vector or scalar once; everywhere else names it.** In `state`, a port's `type`, a slot's params or a member, write `"<vec>"` (the key), never `vector(…)` or `scalar(…)` inline: `vector(…)` inline in `state` (also inside `struct` or `list`) is D023, an inline `scalar(…)` where a type is named is D002, and an input's `type: vector(…)` is D027. A port whose seam is a point or vector (`point2@<frame>`, `vec2@<frame>`) while `types` has no vector of its dims is D027 too (its fix names the line to add).
- **A condition is a bool, always.** An `if`, ternary or loop test, and an operand of `!`, `&&` or `||` in a test, must be a bool: a number, string, vector or optional there is L003, and its tip writes the explicit form (`m == null` / `m != null` for an optional, `n !== 0` for a number, `s !== ""` for a string). There is no option to turn this off, and no `conditions` key (an unknown Dialect key).
- **Most other strictness is off until you turn it on.** Your spec probably refuses things the kit accepts by default. The options: `vector(…, { multiply: "scalar" })` (vector × vector is L003), a convention's `body: "block"` (L012), an object's `rejected: { member: { message, fix } }` (L002), and `helpers: { check: "all" }` (otherwise a helper nobody calls is not checked at all). Always on: a value-returning lambda returns on every path. Read [docs/strictness.md](docs/strictness.md) whenever your spec refuses something in a lambda: it also lists what the kit cannot refuse, which you report as a gap.
- **A slot's `tier`** is Bench unless it says `tier: "cpu"`. A lambda in a CPU-tier slot, and every helper or Library entry it calls, may use what Bench refuses: `while (<test>) { … }`, `do { … } while (<test>)`, a `for` with any start, test or step, a helper that calls itself, and growable lists (`const <xs> = []` takes its item type from its first `<xs>.push(<v>)`; `<xs>.pop()`, `<xs>[<i>] = <v>`; a list literal the lambda changes, or hands to a helper that changes it, grows too; a helper may push onto an empty `[]` the lambda owns, and that push types it), and text (`<s>.utf16Codes()`, a string's UTF-16 code units as a read-only list of numbers; `fromUtf16Codes(<xs>, <a>, <b>)`, the string of a range of such a list: see [docs/lambdas.md](docs/lambdas.md), "What a string can do"). In place of Bench's static bounds it has run-time budgets (steps, call depth, list items made), and a call that runs one out, or stores outside its list, stops the part with N015, naming the line. A list the slot or the host hands in is read-only: copy it first (`const <mine> = [...<xs>]`, L020). A Bench slot's lambda that does any of this keeps S101, L007 or L012, whose message names the tier, and one that calls a helper that does is L019, naming the call chain. `tier: "cpu"` on a slot whose space a `glsl` target accepts is D035. A read `<xs>[<i>]` is possibly empty in both tiers (write `?? <default>`). A string's characters are read through `s.utf16Codes()` and built back with `fromUtf16Codes(<codes>, <a>, <b>)`; `s.length`, `charCodeAt`, indexing and slicing are not in the tier, and neither are functions passed as values.
- **Helpers and Library entries are typed by their calls.** Each parameter takes the one type every call passes; two types is L014. An uncalled helper's parameters have no type, so what it does through them is never checked.
- **Intrinsics** need `ref` and a `spell` per target. At run time a vector is a plain array (`[x, y]`). Read [docs/intrinsics.md](docs/intrinsics.md) when you write one.
- **A convention function** may be called several times per lambda, so it must be pure. Return a string from it to refuse the lambda (B011). Read [docs/state.md](docs/state.md) when a lambda's types depend on what the Program declared before it.
- **`environment(program)`** returns objects whose members merge into the declared ones; repeating a declared member is D007. It may also return `state`: the fields a Program's declarations add to the run's state (next).
- **`text(state)`** prints what a person would see, sized for a model's context. You decide what `state` is; declare it with `state` (next).
- **`state`** (optional) is the shape of the **run's** state: the value `text(state)` and a UI's views are handed while a Program runs. It is not a Grammar construct's `state` (that is build-time, and a different thing). Write a plain object of member types in this Dialect's vocabulary: `state: { <f1>: "f64", <f2>: "bool", <f3>: "<vec>", <f4>: enumOf(["<a>", "<b>"]), <f5>: opt("f64"), <f6>: struct({ <x>: "f64" }), <f7>: list(struct({ <x>: "f64" }), <max>), <f8>: list("str") }` (`<max>`: the most items your spec allows): a state list may leave out its max (a UI reads its `length` and an index, never loops over it), a list elsewhere may not. A nested object must be `struct({ … })`, not a bare `{ … }` (D023). The Dialect value then has `checkState(value)` (every mismatch by path) and its `text` throws on a value that does not fit.
- **Data a Program declares goes in the state.** When a Program declares its own data (a field every `<item>` carries), mark one state struct extensible and have `environment(program)` return a field for each declaration:

  ```js
  state: { <items>: list(struct({ <field>: "f64", <own>: struct({}, { extensible: true }) }), <max>) },   // or the struct itself, with fields of its own
  environment(program) {
    const state = {};
    for (const n of Object.keys(program.<decls> ?? {})) state[n] = "<type>";
    return { …, state };                       // each becomes a field of <own>: <items>[i].<own>.<n>
  },
  ```

  One struct may be extensible (more is D023). A Program field named like one of the struct's own is D007, so keep the Program's fields in a struct of their own, as above. The run checks each state against the Program's fields: one missing or of the wrong type is N002, and a field the Program does not declare is N003 (memory outside the state). There is no cap but the Program's own declarations. A UI and a value output still read only the Dialect's own fields.
- **A slot that says nothing may change nothing.** A lambda changes only the one object it is handed, in an instance space, with each effect listed in its slot's `may`. Read [docs/effects.md](docs/effects.md) when a lambda must write, destroy, draw a random number or add to a total.

## `defineGrammar`

```js
export const <builder> = defineGrammar(<dialect>, {
  root: "<root>",                                // the root construct's name
  params: { slot: "<param>" },                   // the root slot that declares params
  constructs: {
    <root>: {
      opens: [name()],                           // <builder>("<name>"); a bare name() is recorded under `name`: name("<ns>") records it under `<ns>` instead (and declares it in that namespace), name({ as: "<key>" }) under `<key>`
      slots: {
        <param>:  { kind: "decl", args: [name("<param>"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
        <slot1>:  { kind: "decl", args: [name("<ns>"), data({ <field>: recordOf("string") })] },
        fn:       { kind: "unit", unit: "fn" },    // .fn("<name>", (<x>) => <body>): a Program helper
        const:    { kind: "unit", unit: "const" }, // .const("<NAME>", "<value>")
        <slot2>:  { kind: "decl", args: [data("string")], once: true, required: true },
      },
      rejected: { <word>: { message: "<why refused>", fix: "<what to write instead>" } },
      check(record, ctx) { … },                  // at .check()/.build(); the root's also sees `units`
    },
    <child>: {
      parent: "<root>",                          // opened by calling .<child>(…) on the root's builder
      required: true,                            // a program with none is B005
      opens: [name(), ref("<ns>", { as: "from" })],   // .<child>("<name>", "<ref>"); the child's name is `name` in its record
      record: "calls",                           // keep its calls as one ordered list; needed for state
      state: {
        init(opened, { program, stateOf }) { return { <members>: { ...program.<ns>[opened.from].<members> } }; },
        step(state, call, inferred, ctx) {
          if (call.slot === "<slot3>") return { <members>: { ...state.<members>, [call.args[0]]: inferred } };
          return state;
        },
        names: { <ns2>: (state) => Object.keys(state.<members>) },   // ref("<ns2>") resolves here, per step (in the opening arguments: against init's state)
      },
      slots: {
        <slot3>: { kind: "decl", args: [data("string"), lambda("<convention>")] },
        <slot4>: { kind: "decl", args: [lambda("<convention>")] },
        <slot5>: { kind: "decl", args: [rest(ref("<ns2>"))] },
        <slot6>: { kind: "decl", args: [data("number")], check(call, ctx) { if (call.args[0] < <min>) ctx.error("<code>", "<message>", { arg: 0 }); } },
      },
    },
  },
});
```

**Arguments.**

- `name(ns)` declares a name. It is unique across the **whole Program** (B002), unless `name(ns, { within: "<construct>" })` makes it unique within each `<construct>` instance ([docs/names.md](docs/names.md)). It must be a JavaScript identifier (`_x` and `h$t` pass; `9jet` is B004), and no option narrows that. The root's opening name, the Program's own, may be any non-empty string.
- `ref(ns)` names a declared one, earlier or later (B003, with a did-you-mean). **A `ref` may also sit inside a `data` shape, at any depth**: `data({ <field1>: ref("<ns>"), <field2>: "string" })`, `data(listOf(ref("<ns>")))`, `oneOf(…)`. That is how one argument names a thing and something of it (a part and its port), or a list of things, and it resolves forward with the same B003 and did-you-mean, so nothing needs a text address you check by hand or a declare-before-use rule.
- **Each name used once.** `ref("<ns>", { use: "once" })`, at the top of an argument or anywhere in a shape (`<cell>: oneOf("<row>", ref("<ns>", { use: "once" }))`): across the whole Program, every name declared in `<ns>` is named exactly once by an argument written through a `ref` that carries `use`. A second use is B018 at the second (in the order your Program makes its calls), saying where the first is; a name never used is B019 at the call that declares it. `use: "atMostOnce"` refuses only the second use. `ref("<ns>", { use: "once", tip: "<what to do>" })` puts your own fix line on both. While a call that could name a `<ns>` is refused for its shape (B004), no `<ns>` is B019: fix the B004 first, and a name still unused is said then. A `ref("<ns>")` without `use` counts toward neither, so another slot may still name the same thing freely. With `name("<ns>", { within: "<construct>" })`, once is once per `<construct>` instance. You write no check for either. `use` needs a `name("<ns>")` of your Grammar (D011 otherwise: an input or a state's names cannot be counted).
- `data(shape)` is a value of a shape (B004). Shapes: `"number" "string" "boolean" "string[]" "number[]"`, an object of shapes (`"key?"` optional), `oneOf(…)`, `enumOf([...])`, `recordOf(shape)`, `listOf(shape)`, with `ref`, `handle` and `lambda` allowed inside. An object or a record shape takes a plain object only: a builder chain or a handle there is B004. An object shape takes only the keys it declares: a value with another key is B004, naming the key and the keys the shape takes. `listOf(shape)` takes an empty list; `listOf(shape, { min: <n> })` needs at least `<n>` items (B004, saying how many). A number takes bounds, also inside a shape: `data("number", { min: <min>, max: <max>, whole: true })` (bounds from your spec); `min` and `max` allow their own value, and `above: <n>` and `below: <n>` do not (`data("number", { above: 0 })` is positive; a value on the bound is B004). `Infinity` and `NaN` are B004. **The record** holds the value as written, keys as you named them (an omitted `"key?"` is absent): `{ <field>: <v> }` for `args: [data({ <field>: "number" })]`. With `once`, `record.<slot>` is that object; without, a list of one per call. After `name(<ns>)`, `record.<slot>` is an object keyed by the declared names (the key is the name you wrote, not `<ns>`); each value is the one argument after the name if there is exactly one spec, else the list of the arguments after it, and always a list when that argument is `rest(…)`, even for one value or none (see [docs/record.md](docs/record.md)).
- **A shape with a name, and a tree.** A Grammar may name its shapes in `shapes`, beside `root` and `constructs`, and a named shape may hold itself. That is how one argument takes a tree, written as a nested literal at the call:

  ```js
  shapes: {                                       // each key is a shape name, written wherever "number" may be
    <node>: { <field>: "number", "<inside>?": listOf("<node>") },   // inside it, "<node>" is this shape again
    <node2>: data(<shape>, { depth: <max> }),     // optional: a <node2> nests at most <max> deep (from your spec)
  },
  constructs: { <root>: { opens: [name()], slots: { <slot>: { kind: "decl", args: [data("<node>")], once: true } } } },
  ```

  - **A shape name** is an identifier of yours, not one of the kit's five. Write it in any shape, in `shapes` or in a slot's `args`: `data("<node>")`, `listOf("<node>")`, `recordOf("<node>")`, `oneOf("<node>", "string")`, `{ <key>: "<node>" }`. A name `shapes` does not declare is D011, with a did-you-mean. Shapes may hold each other: `<cell>: oneOf("<row>", "<column>", ref("<ns>"))`, with `<row>: { <rowKey>: listOf("<cell>") }` and `<column>: { <columnKey>: listOf("<cell>") }`; give each kind of node a key the others lack, so a value fits one of them.
  - **A shape must be able to stop** (D036, each case with its own tip). It may hold itself only under an object key, a `listOf` or a `recordOf`, and some value of it must hold no further value of it: an optional key (`"<key>?"`), a list (which may be empty, unless it has a `min`), or a `oneOf` branch without it. `{ <key>: "<node>" }` inside `<node>` never ends; `oneOf("<node>", "string")` as `<node>` itself never begins. A JavaScript shape object that holds itself (`const s = {}; s.<key> = listOf(s)`) is D036 too: name it instead.
  - **Depth** is counted per shape name: a `<node>` directly in the argument is 1 deep, and a `<node>` inside *k* other `<node>` values is *k* + 1 deep, whatever other shapes lie between. A value deeper than the shape's `depth` is B004 at the call, naming the place and the bound (`… item 1: this <node> is 4 deep, and a <node> nests at most 3 (depth: 3)`). With or without a `depth`, the kit refuses a value past 64 levels of one named shape (B004). `depth` is a whole number from 1 to 64, only on a `shapes` entry, only on a shape that holds itself (D011).
  - **Every argument has three limits**, named shapes or not, each B004 at the call. (1) It holds at most **100,000 values**: every object, list and leaf, and an object used in several places counts once per place, since a value is the tree it writes out (a `const` used twice is fine and is two values). (2) No value is more than **512 shapes** down from it (each name, object, list, record, `oneOf`, `data()` and the leaf itself is one); shapes written more than 512 deep inline are D011 at `defineGrammar`. (3) It **never holds itself**, not even under a key the shape does not take (`<child>.<parent> = <holder>`): leave back-pointers out. A value past (1) or one that holds itself gets that one diagnostic and no other.
  - **A nested value declares nothing.** `name()` inside a shape is refused (D011). A `ref("<ns>")` inside a nested value names a `<ns>` the Program declares with a slot, earlier or later, exactly as a `ref()` at the top of an argument does (B003, with a did-you-mean). So a node that something else must point at is declared by a slot and held in the tree by its name.
  - **The record** holds the value as written, nested as written: your keys, an omitted `"<key>?"` absent, a lambda as its source text, a ref as the name. The kit adds no key, tag or id, and a shape name leaves no trace.
  - **A misfit names its own place once**, however deep: `argument 1, key '<inside>', item 2, key '<field>': expected a number, got "5"`. Under a `oneOf`, a value that fits one branch but for one field is told that field; a value of no branch's kind gets the list of every form.
  - **An address** reaches any place in a nested value by its path, as in any argument: `arg.<tag>.<slot>:0.<inside>[<i>].<inside>[<i>].<field>`, and its site carries that leaf's bounds. The page writes a number, string or boolean back into the literal there, so write the tree as a literal at the call: a part of it held in a `const` or returned by a helper of your own still builds, and cannot be edited from the page (H011).
- `program("<ns>")` takes **another language's Program**: `.<slot>(<part>)`, where `<part>` is a builder chain, what a package's builder returned (`<builder2>("<part>").<…>`), held in a `const` or written in place. Anything else is B004. It is the first argument of its slot, `args: [program("<ns>")]`, or `[program("<ns>"), data({ <…> })]` for `.<slot>(<part>, { <…> })`. It declares the Program's opening name in `<ns>`, as `name("<ns>")` would: unique (B002) and an identifier (B004); no two Programs your Program holds share a name, and a Program cannot hold itself. `program("<ns>", { dialect: "<Dialect name>" })` takes only a Program of that language (B004, naming both); without it, one of any language. **The record** keys the slot by the Program's name, and the Program's own entry is `{ dialect: "<its Dialect's name>" }`: the value under its name when `program()` is the slot's only spec, else the first item of that call's list. The held Program's record is never in yours. **The kit builds, checks and lowers the held Program with its own Grammar**, once however many Programs hold it, and reports its diagnostics with yours, each at its own line (one inside a lambda at the call that holds the lambda, one inside a helper or constant at the Program's opening, with the source and the place in it under `lambda`); while it does not build or does not lower, yours is not built, no check of yours runs and nothing that names it is judged. **Holding is not running:** nothing steps or wires a Program because yours holds it. Wherever else a Program already held is named (inside a shape, or in another slot), write `ref("<ns>")`: at the call it takes the Program itself, `{ <key>: <part> }`, never its name as text (B004, with the fix), resolved forward like any ref (B003), and its record form is the name. Not built (D011): `program()` in `opens`, inside `opt` or `rest`, on a `record: "calls"` construct, or in a namespace a `name()` also declares into.
- `handle(<side>, { of: "<ns>" })` takes **a handle** of a Program held in `<ns>`: `<part>.out.<port>`, `<part>.in.<port>`, `<part>.frame.<frame>`, `<part>.param.<param>` or `<part>.view.<view>` (Seams, "Handles"). `<side>` is one of `"out" "in" "frame" "param" "view"`, or a list of them (`handle(["in", "param"], { of: "<ns>" })`); `kind: "event"` or `"value"` narrows an `out` or an `in`, as `ref("in", { kind })` does. It goes at the top of `args` or inside any shape, as `ref` does: `data({ <key>: handle("in", { of: "<ns>", kind: "event" }), <field>: "number" })`. **The kit checks it at the call.** Not a handle is B004 (text such as `"<part>.out.<port>"` gets the fix to write the handle). A side the place does not take is B004, naming both. A Program yours does not hold in `<ns>` is B003, resolved forward: it may be handed over after the call. A member the part lacks is B003, with a did-you-mean and the members it has. A port of the other kind is B003, naming the kind and the members that fit. **The record form** is `{ part: "<part>", side: "<side>", name: "<member>" }`; a member of a port family (Seams, "Port families") adds `member: "<name>"`, and `handle(<side>, { of: "<ns>", family: true })` takes a whole family and nothing else (`<side>` is `"out"`, `"in"` or both; record form `{ part, side, name, family: true }`). A family where a port is taken, and a port or member where a family is taken, are B004. A handle is still not a JavaScript value: reading, comparing or doing arithmetic on one in a Program's code is refused (S301, a code the kit keeps) by `.check()`, `.build()` and `run` of the Program that holds its part, and of a holder for its own handles. A handle only tested or compared (`if (<part>.out.<port>)`, `!<…>`, `===`) cannot be noticed as the code runs: `scanHandleTests(<text>, "<file>")`, from `"kit/define"`, gives an S301 for each one in a file's text. It goes by shape (a chain ending `.out.<x>`, `.in.<x>`, `.frame.<x>`, `.param.<x>`, `.view.<x>`), so call it only on a file that holds Programs. The kit runs it itself on a workbench file, and on a package example that holds Programs (when it plays alone and in the check). `of` must name a namespace a `program()` of yours declares (D011, with a did-you-mean). **A view is known through `defineUI`:** once the part's package has called `defineUI(<builder>, { views })`, `<part>.view.<view>` is known like a port and carries the view's `label` and `frame`; a view the UI does not declare is B003 with a did-you-mean, and with no UI defined for that Grammar the B003 says so and names `defineUI`.
- `lambda(convention)` is a Runtime Lambda. It also accepts a top-level helper's name or source text; nothing requires an arrow written in place.
- `opt(spec)` and `rest(spec)` go last. `rest(spec)` takes no values by default; `rest(spec, { min: 1 })` needs at least one (B004, saying how many). `rest(spec)` is for a decl slot only: an opening argument is one value under one record key, so `opens` refuses it (D019). An opening argument's spec takes `{ as: "key" }` last to name its record key.

**A check over a nested value.** A construct's or the root's check asks for every value of a named shape in a slot's calls; a slot's own `check(call, ctx)` calls `ctx.nodes()` for its call's:

```js
check(record, ctx) {
  for (const <node> of ctx.nodes("<slot>")) {
    // <node>.value   the value as written (the same object the record holds)
    // <node>.shape   its shape name, "<row>"
    // <node>.parent  the node that holds it, or null at the top of the argument
    // <node>.depth   1 at the top, counted in nodes
    // <node>.at      where it is: pass it to ctx.error
    if (<node>.shape === "<row>" && <node>.value.<rowKey>.length === 0)
      ctx.error("<code>", "<message>", { at: <node>.at, tip: "<tip>" });
  }
}
```

- Nodes come parents before children, over every call of `<slot>` in the construct being checked. A list's items come in the order written; an object's nodes come in the order the shape lists its keys, not the order the value wrote them. A slot the construct lacks throws.
- A value reached through a `oneOf` that names shapes is one node, with the shape of the branch it took. A plain value (a number, a string, a ref's name) is not a node, whatever names it: read it from its node's `value`. An object or a list under no shape name is not one either.
- **A call whose argument did not fit its shape gives no nodes** (the kit has already said B004), so the loop needs no guard against a malformed value.
- `ctx.error(code, message, { at: <node>.at })` places the error at that node: the call's line, and the message opens with the place inside it as B004 says it (`argument 1, key '<rowKey>', item 2: <message>`). `<node>.at` is `{ slot, name | index, arg, path, address }`; you may write `{ slot, name | index, arg, path }` by hand (`arg` the argument's position from 0, `path` the keys and indexes inside it).
- `<node>.at.address` is the node's Argument address (`arg.<tag>.<slot>#<n>:0.<rowKey>[1]`; the grammar is under [Targets and Grips](#targets-and-grips)), for a runtime or a UI that must name it.

**A check that reads a held Program.** Every check of your Grammar (a slot's, a construct's, the root's) has `ctx.programs`, what the Programs your Program holds declare:

```js
check(call, ctx) {
  const <h> = call.args[<i>];                                  // a handle's record form
  const <port> = ctx.programs[<h>.part][<h>.side][<h>.name];   // what the part's Dialect declares there
  const <why> = seamProblem(<port>, call.args[<j>]);           // null, or why the value is not one of its records
  if (<why>) ctx.error("<code>", <why>, { arg: <j> });
}
```

- `ctx.programs.<part>` is `{ name, dialect: "<Dialect name>", out, in, frame, edges, param, view }`. Each side is an object by member name: a port is data, `{ seam: "<seam as text>", kind: "event" | "value", fields, note }`, with `fields` only when its seam is a record (an Event's record too): `{ <field>: { type: "<seam type as text>", default, options } }`, `default` only where the seam gives one and `options` (the values) only when the type is an enum. An input (not an output) also has `required` (true or false), a value input with a default has `default` (the value), and an Event input has `delivery` (`"reliable"` or `{ keepLast: <n> }`). A frame is `{ dims, extent }`, `extent` the box `{ min, max }` it spans for the Program as it is finally, only on a frame that declares one; `edges` lists the Dialect's own `{ from, to, scale, offset }` for that Program, `scale` and `offset` one number per axis, `[]` when it has none; a param is its declaration; a view is `{ label, frame }` (`frame` null when it declares none; no views until the part's package defines its UI). **There is no `record`:** a check reads what the held Program's language declares, never what that Program wrote.
- **Families and declared outputs.** A port family is `{ family: "each" | "to", of: "<ns>", note, members: { "<member>": <port> } }`; a `to` member is the input it names read as a port, with `to: { part, side: "in", name }` (and `member` for an input of a family). A `declared` output also has `value`, for the Program as built: `ctx.programs.<part>.out.<port>.value`. Test with `"value" in <port>`.
- **A name that is not there is refused, never `undefined`:** a part, a member of a side, a field, a key the thing lacks. The check stops with D037 at its own line in your Grammar file, listing the names there are. Do not guard a read with `?.` or `??`. This holds for lists too (an index past the end, a name a list lacks), and for a port or a part written into text (`${<port>}`): it is not a value. Only `then` and `toJSON`, which JavaScript asks of any object, answer `undefined` when absent. Nothing in `ctx.programs` takes a write. List with `Object.keys(ctx.programs)` or `Object.keys(<part>.in)`, and test a key only some have (`fields`, `default`, `options`, `delivery`, `extent`) with `in`: `"fields" in <port>`.
- **A slot's check sees the Programs handed over before its call, and those its own arguments name.** Once there is one to see, the check runs not at its call but when the Program is checked (`.check()`, `.build()`, `run`), so a held Program is read as it is finally; `call.args`, `ctx.program`, `ctx.nodes` and `at` stay as of the call. A check of a Grammar that takes Programs is synchronous: one that returns a Promise is D038. A construct's and the root's check see them all, whatever their order in the file: a check that compares across Programs goes there. Checks only: `environment`, a convention and a runtime do not get `ctx.programs`.
- `seamProblem(<port or field>, <value>)`, from `"kit/define"`, judges a literal against a port or a field read from `ctx.programs`: null when it fits, else the reason as text. An Event port is judged as one of its records (every key a field, every field without a default given, each value of its type); any other port or field as its own type. Use it instead of reading `type` apart.

**Slot options:** `once`, `required`, `as` (the record key), `check(call, ctx)`. Your checks report with `ctx.error(code, message, { tip, arg, suggest, fix, at })` (`at: { slot: "<slot>", name: "<declared name>" }` places the error at that call of the construct the check belongs to (the root's check: the root's own calls, not a child construct's), `index: <n>` in place of `name` for a slot with no `name()`; without it a construct's error lands on the Program's opening line); the code is one letter of your own and three digits (not `B C D G H J K L N P S U V W`, which the kit keeps; `ctx.error` with one throws). `fix` prints as `fix: write <fix>`, so put advice in `tip`. **A check that warns** calls `ctx.warn("<code>", "<message>", { tip: "<tip>" })`, which takes what `ctx.error` takes, on every check your Grammar has (not in `step`): the warning is reported with the errors and stops nothing, so `.build()` and `run` still give a record (`run` and `.check()` return the warning; `.build()` returns only the record). Read [docs/codes.md](docs/codes.md) before you write checks, or when a code is new to you.

**The record** is what `.build()` returns, and what checks, `environment`, `init` and conventions read. The Program below builds to a record of this shape:

```js
{ name: "<name>", params: { <param>: { value: <v>, min: <min>, max: <max> } }, <slot2>: "<text>",
  <slot1>: { <name1>: { <field>: … } },
  <child>: [{ name: "<name2>", from: "<ref>", calls: [{ slot: "<slot3>", args: ["<text>", "(<r>) => …"] }, …] }],
  units: [ /* top-level helpers and constants the lambdas read */ ] }
```

Three traps: a `once` slot with one argument holds the bare value, not an array; a child list is present and empty when there are no children; a `record: "calls"` construct keeps only `calls`, no key per slot. Read [docs/record.md](docs/record.md) before any code reads the record.

## `defineUI`

```js
export const <ui> = defineUI(<builder>, {      // <builder>: what defineGrammar returned
  views: { <view>: { render: "./<file>.js" } },   // how a part is drawn, or panel: "./<file>.js" for boxes and text: Views, below; none: your Dialect's text(state)
  controls: { <input>: { kind: "<kind>", label: "<label>", <the kind's keys> } },   // one per Event input a person plays, named by it
  grips: { <grip>: { each?: "<state list>", kind: "<grip kind>", at: (<item>, s, $) => [<x>, <y>], to: (<item>, s, $) => "<target>" } },   // also axis and center, lambdas: Targets and Grips, below
  actions: { <action>: { label: "<label>", module: "./<file>.js", export: "<name>", gives: "file" } },
  tiles: { <tile>: { title: "<title>", body: [   // readouts, in order: stat, check, table, plot, runs, text; shown in the part's panel
    { kind: "stat", label: "<label>", value: (s) => s.<list>.length, max: "<state field>" },
    { kind: "table", label: "<label>", rows: "<list>", columns: ["<field>", { label: "<label>", value: (row) => row.<field> }] },
  ] } },
  annotate: { traces: { <trace>: { note: "<what it shows>" } } },
}, { moduleText });                           // moduleText(path): a package file's text, for the views' module checks (optional)
```

A part is shown by its **views** (below). With none, it is shown by your Dialect's `text(state)`, which stays required.

The UI reads the **run's state your Dialect's `state` declares** (above): a path is `"bounds.width"` and stops at a list; a lambda is `(s, $) => …` (a table column's `(row, s, $) => …`). A UI has no `state` key (`U001`), and a Dialect with no `state` is `U013`. The refusals are `U` codes with a fix, collected in one `DefinitionError`; the full list is `UI_CODES` in [define/codes.js](define/codes.js), and the keys and rules are in [define/README.md](define/README.md#defineui).

`defineUI` checks the lambdas without a Program; `<ui>.lower(record)` types them against one (the record `run` or `.build()` gives), as your Grammar's `lower` does a Program's lambdas. `$` has the params that Program declares (so `$.<param>` is `L002` in a Program without that param), and each key's result must be its type: `badIf` and `expect` a bool; `max` and `y` a number; a stat's or column's `value` a number or string; a text's `value` a string; `badge` a string or `null`; `tone` one of `"good" "warn" "bad" "dim"` or `null`. A lambda may have no effect (`L004`). It returns `kernels` by id (`tiles.<tile>.body[0].value`) and `diagnostics`, each an `L` code carrying the `id`, `tile` and `key` of its lambda. A host runs them with `<ui>.compile(record).evaluate(<state>, <$>)` (every tile and annotation as data).

**Controls.** A Control is named by the Event input it plays: `controls: { <input>: { kind: "<kind>", label?: "<label>", <the kind's keys> } }`, and that name is the only binding. The kinds are a closed list, each making a record. `<input>`'s seam in your Dialect is `Event<` that record `>` and must fit it (`U016`, both seams printed); a name that is no Event input is `U015`, and a malformed Control `U017`. A send's `value` (a view's gesture, a panel's `send`) is one such record, with every field.

| `kind` | Its keys (`?` optional) | The record |
|---|---|---|
| `buttons` | `buttons: ["<button>", …]` (1 to 16 identifiers), `grid?: [["<button>" \| null, …], …]`, `keys?: { <button>: ["<code>", …] }`, `gamepad?: { <button>: <index> }` | `{ <button>: bool, … }`: every button, true while held |
| `toggle` | `value: <bool>`, `keys?: ["<code>", …]` | `{ value: bool }` |
| `number` | `min`, `max`, `value`, `step?`, `curve?: "linear" \| "log"`, `look?`, `keys?: { down: ["<code>"], up: ["<code>"] }`, `gamepad?: { axis: <index> }`, `midi?: { cc: <n> }` | `{ value: f64 }` |
| `vector` | `dims: 2 \| 3`, `min`, `max`, `value: [<n>, …]` | `{ value: vec2 }` (or `vec3`) |
| `color` | `value: [<r>, <g>, <b>]` (each 0 to 1) | `{ value: vec3 }` |
| `choice` | `options: ["<option>", …]`, `value`, `look?`, `keys?: { prev: ["<code>"], next: ["<code>"] }` | `{ value: '<option>' \| … }` |
| `text` | `value?`, `max?` (characters), `lines?` | `{ value: str }` |
| `pick` | `file: "<data file>"`, `key: "<column>"`, `value`, `show?`, `map?`, `carry?: { <column>: "f64" \| "str" }` | `{ value: str, <column>: f64 \| str, … }` |
| `points` | `max`, `x: [<min>, <max>]`, `y: [<min>, <max>]`, `value: [[<x>, <y>], …]`, `look?` | `{ value: list<vec2, <max>> }` |
| `triggers` | `count` (1 to 128), `first?`, `keys?: ["<code>", …]`, `midi?: { notes: true }` | `{ index: f64, on: bool, velocity: f64 }` |
| `record` | none of its own | the Event input's own record, as your Dialect declares it |

Every kind also takes `label?`, `note?`, `perFrame?`, `latency?`, `each?` (`each: (record) => [{ key: "<key>" }]`, a function of the built record: one keyed instance per entry it returns, the record gaining `key: str`) and `to?` (the text `"param.<name>"` or `"arg.<address>"`, not a lambda: a release writes the literal back; the [address grammar](#targets-and-grips) is one place); a `record` Control takes only `label?`, `note?`, `perFrame?` and `latency?`. [define/README.md](define/README.md#defineui), "Declared Controls", says more of each.

**Every record sent is delivered, equal to the last one or not.** A click on a `wb-control` element, or on a panel's button, sends one record, for a Control of any kind, and nothing at the release, so a step that acts once a click counts records (of a `buttons` Control, those with the button true), not changes from the record before. Past the input's maximum per step (your runtime's `events`), the page keeps the first ones and the latest (a keyed Control's: the latest of each key); a `triggers` or `record` Control's records wait for the next step instead.

**A `record` Control is for what no other kind holds** (which thing, put where): only your view sends it, and the `controls` view draws nothing for it. The kit refuses a record with an unknown field, a missing field with no default or a wrong type (`N012`). A number in it has no declared range, so your step checks it. Each part has its own, and a workbench file writes no wire for it ([workbench/README.md](workbench/README.md#the-page)).

**The keys you give are the page's only keys:** the kit has none of its own. A wired Control's keys play (after the page's one click to start) whether or not any view shows it, and a layout with no `controls` cell still leaves the on-screen forms in the page's side column. What a person points at is the view's own listener or gesture attribute, which sends a declared Control's record (Views, below). A Grip drags a target; a view with a frame draws its handle, and its range is the target's own (your Grammar's `data("number", { min, max })`, or the param's).

### Targets and Grips

A target is where a Control, Grip, `wb-edit` or `send` writes: `"param.<name>"` or `"arg.<address>"`. **An Argument address** names one argument of one builder call, and is the one grammar every other section links to:

```
arg.<tag>.<slot>#<n>:<i>.<path>
```

- `<tag>` is the **name of the instance that made the call**: for a call on the root, the name the Program opens with (`<builder>("<name>")`, so `<name>`); for a call on a child construct, that child's own opening name (`name()`), or, with no name, its construct's name. A second instance with the same name is `<name>~2`, then `~3`.
- `<slot>` is the slot's method name. `#<n>` is which call of that slot, counted from 0 in the order the Program makes them (`#0` is the first `.<slot>(…)`), and is left out for a `once` slot.
- `:<i>` is the argument, from 0. An opening argument has none, nor has one the text leaves out.
- `.<path>` goes into the argument: `.<key>` for an object's key, `[<i>]` for a list's item, as deep as the value goes; empty for a bare argument. The leaf must be a number, string or boolean literal written at the call, or the page cannot write it back (H011).
- When two Programs of one file make a call at one address, put the Program's name and a slash first: `<part>/<tag>.<slot>#<n>:<i>`.

A Grip's or Control's `to` that is not a param is spelled this way by hand: the kit lists no addresses, apart from what `wb show` prints for each Control with a `to`, and what [`wb run --input`](#playing-a-workbench-wb-run) names from a part's Grips when an address reaches no call.

**Grips.** `grips: { <grip>: { kind, at, to, axis?, center?, unit?, step?, label?, each?, frame? } }`. With `each` (a state list) the lambdas are `(<item>, s, $)` and there is one handle per item; without it, `(s, $)`. `at`, `axis` and `center` are lambdas that give a point `[<x>, <y>]` in the view's frame; **a Grip's `to` is a lambda that gives the target as text** (`"param.<name>"` or `"arg.<address>"`), unlike a Control's `to`, which is the text itself. `axis` is required for `length`, `center` for `rotate` and `scale` (`U018`). The value is always worked from the target's value at the pointer's down, `v0`, and where the pointer went since, `p0` to `p`, in frame units:

| `kind` | The target holds | The value a drag gives |
|---|---|---|
| `translate` | two numbers (a list `[<x>, <y>]`) | `[v0.x + (p.x - p0.x), v0.y + (p.y - p0.y)]`, each clamped alone |
| `length` | one number | `v0 + ((p - p0) · axis) / (axis · axis)`: `axis` is the frame vector one unit of the value moves the handle, so its size is the scale (`[100, 0]` is 100 frame units for 1) |
| `rotate` | one number | `v0 + ` the signed angle at `center` from `p0` to `p`, in `unit` (`"deg"`, the default, or `"rad"`); positive turns the frame's +x toward +y |
| `scale` | one number | `v0 *` (the distance from `center` to `p`) `/` (the distance from `center` to `p0`); `v0` unchanged when `p0` is at `center` |

Then the value is clamped to the target's own bounds (the Grammar's `data("number", { min, max, whole })`, or the param's `min` and `max`; a Grip has no range of its own), and rounded: to a whole number for a `whole` target, else to `step` (Alt held suspends it), else to the 15 digits a double holds.

### Views: a package's web views

A **view** is a picture of one part that your package declares: the one way a package shows a picture. ([The view contract draft](../project/2026-11-29-view-contract-draft.md) has the reasons.) The host hands it one frozen `snapshot` whenever the shown instant changes, and it draws one of two ways:

- **`render`: a pure function that returns markup** (SVG or HTML). The kit's own element puts the markup on the page, keeps it current, applies the frame rule and turns the gestures the markup declares into events. Because it is a function from data to text, the kit runs it for you: when the workbench loads, and after every interaction of a generated fuzz run. **Use this first, for SVG and static markup: a grid of notes, a page of boxes, a cross-section, a chart, a plugin face.** ([view/README.md](view/README.md) has the markup rules.) **A `render` view is on light paper in both themes** (white, dark ink, light native widgets): write it for a light page, and a view that paints its own dark ground sets its own ink ([view/README.md](view/README.md#the-paper)).
- **A custom element**, the escape hatch, for what markup cannot say: Canvas, WebGL, state of the view's own, a list that changes in its middle under a focused input ([below](#a-custom-element-the-escape-hatch)). Nothing runs it but a browser.

**What a package shows, and what crosses a wire.** What crosses a wire between packages is data, never a picture: a list of boxes, outlines, a prescription, a point (Seams). The package that wants to show it draws it in its own view, from an input it declares. Several packages' pictures become one in the workbench file, which stacks their views (`.show({ stack: [<part1>.view.<view>, <part2>.view.<view>] })`; [workbench/README.md](workbench/README.md#the-page-tree)); a package never draws another's.

```js
import { defineUI, tabs, split, stack } from "kit/define";

export const <ui> = defineUI(<builder>, {
  views: {
    <view>: {
      render: "./<file>.js",               // the package file that exports render(snapshot); list it in the manifest's "modules"
      label: "<label>",                    // optional: what a tab shows (the view's name otherwise)
      frame: "<frame>",                    // optional: the Dialect frame it draws in; needed to stack it and to get Grips
      fit: "width",                        // optional, with a frame: fill the cell's width and scroll down (a tall page); left out, the view is fitted whole
      hits: "<marked | all | none>",       // optional: what the view takes of the pointer in a stack (`layout`, below)
      reads: { <read>: (s, $) => <value> },   // optional: values computed for this view, checked as every UI lambda is
    },
  },
  layout: split("row", [<fraction>, <fraction>], tabs("<view>", "<view>"), "<generated view>"),   // optional: where they go when the package is shown alone
  controls: { … }, grips: { … },
});
```

```js
// <file>.js
export function render(snapshot) {
  return `<svg> … </svg>`;                  // the same snapshot always gives the same string: no clock, no counter, nothing kept
}
```

**A view decides nothing.** Anything worth testing, replaying or wiring to another package is in the state, an output or a read. The view maps the snapshot to a picture and gestures to events; a decision inside it is a bug, because nothing checks it and no test can ask for it.

**`reads`.** Each is a lambda `(s, $) => <value>`, under the rules of every UI lambda (`U007`; no effect, `L004`). Typed against a Program, it must give a number, a string, a bool, a vector, a struct, or a list with a max, of those (an optional of one is `null` when empty); anything else is `U023`. A read cannot fill a list in a loop (a list filled at run time is not a UI lambda's): compute the list into the state, with a max, and read it from there. An item read by index may be empty, so guard it (`L008`). A read that passes `defineUI` and does not lower for a Program (its result's shape is known only then) is listed when the workbench loads, with its part and `views.<view>.reads.<read>`; the page still runs, and the read is `{ error }` in the snapshot.

**The snapshot** is what `render` is called with (and what a custom element's `snapshot` property is set to):

```js
snapshot = {
  T: <seconds>,                            // the run's time, for display only
  state: <state>,                          // the part's committed state, frozen
  params: { <param>: <value> },
  ranges: { <param>: { min: <min>, max: <max>, step: <step> } },   // each param's declared range, step only where declared; a param without both min and max is not in it
  outputs: { <port>: <value> },            // the part's value outputs at this instant
  reads: { <read>: <value> },              // this view's reads; one that failed is { error: "<message>" }
  grips: [{ id: "<grip>", index: <n>, kind: "<grip kind>", label?: "<label>", at: [<x>, <y>], disabled: <bool> }],   // the Grips in this view's frame
  frame: { name: "<frame>", extent: { min: [<x>, <y>], max: [<x>, <y>] } },   // null when the view declares no frame
  status: { paused: <bool>, live: <bool> },   // live: false while scrubbed back
};
```

A view sees its own part only: what it needs from another package arrives over a wire into its part. A vector is the kit's JS value for one (an array of its components). Make `render` total (a list may be empty, a read may be `{ error }`): a view that throws is listed once (`H015`), its part is shown by its text until the next rebuild, and the run goes on.

**The markup** is well formed, XML style: close every tag (`<input …/>`), quote every attribute's value (`checked="checked"`), and write `<` and `&` as `&lt;` and `&amp;`. Escape any text that comes from the state yourself (a title a person typed may hold `<`): `const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");`. A native control shows the snapshot's value through its `value` attribute (`checked="checked"` for a checkbox; `value` on a `<select>` too). The page is updated in place on every snapshot, so focus, a caret and a drag survive, and the control a person is in is never written over.

**Gestures are attributes** ([view/README.md](view/README.md#the-gesture-attributes) has the table):

```html
<<element> wb-grip="<grip>" wb-index="<n>" wb-at="<x> <y>" …/>            <!-- the handle of a Grip (wb-index: which item of an each Grip) -->
<input type="range" min="<min>" max="<max>" wb-control="<input>" value="<value>"/>   <!-- bound to the Control's record field "value" (wb-field names another) -->
<input type="number" min="<min>" max="<max>" wb-param="<param>" value="<value>"/>     <!-- bound to a param; wb-edit="arg.<address>" binds an argument -->
<<element> wb-control="<input>" wb-value='{"<field>": <value>}'>…</<element>>   <!-- a click on any element sends the record; with wb-param or wb-edit, the value -->
<<element> wb-drag="<input>" wb-value='{"<field>": <value>}' wb-point="<field>" wb-phase="<field>">…</<element>>   <!-- a drag from it sends the record Control <input> -->
<<element> wb-over='{"<field>": <value>}'>…</<element>>   <!-- a target: what a drag's record gains while the pointer is over it -->
```

A bound input (`<input>`, `<select>`, `<textarea>`) previews while it moves and commits when it changes; a range or number input sends a number, a checkbox a bool, anything else a string. Give it the Control's own `min` and `max` (a text's `maxlength`; for a param, `snapshot.ranges.<param>`'s, not a copy), and bind each field to an input that sends its type: the host refuses a value outside the declaration and never clamps it. A handle is dragged by the kit: you only mark it. A click's place is the element's own: draw one element for each thing a person may point at (a cell, a box), each with its own `wb-value`. A click sends what its element held when the button went down, whatever has been rendered since, and nothing if the press began elsewhere.

**A drag** (`wb-drag`, on an element that is no native input) moves what only the run holds, and sends a `record` Control (Controls, above):

- **The record** is `wb-value`, then the target's `wb-over`, then the `wb-point` and `wb-phase` fields, each named once. `wb-value`, `wb-point` and `wb-phase` may each be left out.
- **The target** is the nearest element with a fitting `wb-over` at or around what is under the pointer, alone. It fits a drag when every field it names is a field of that drag's record; one that does not fit is looked past, to one around it or beneath. The dragged thing (any element with the same `wb-drag` and `wb-value`) and what it holds are skipped, not what is around it: an HTML box that holds it is still under the pointer, but an SVG `<g>` is only where something else in it is painted, so draw such a target as a shape behind. An SVG shape with `fill="none"` is not under the pointer: use `fill="transparent"`.
- **`wb-point="<field>"`** (a view with a frame) fills a field that takes a point with a frame point, held inside the frame: the pointer's. With `wb-at` on the same element, which is a frame point and no pixel position, it is that point moved as far as the pointer has traveled. So with `wb-at="<its start> <its row>"` on a bar, the field gets the new start and row wherever the bar was taken hold of. `wb-from="<x> <y>"` names that start point without moving the element (`wb-at` draws it in pixels), so a shape drawn in frame units can be its own handle; it takes `wb-point` and wins over `wb-at`.
- **A drag needs a target** when its record has a field it does not fill that has no default, or, with no `wb-point`, one that a `wb-over` gives. Over none it sends nothing, and a release there cancels.
- **A drag begins after 3 px**, and no click follows it. A press and release in place is a click: one element may have both `wb-control` and `wb-drag`, and both read its `wb-value`; a field the click leaves out takes the input's default. Where the click and the drag need different records, put the click on a child element.
- **Without `wb-phase`** it sends one record, at the release. **With it**, the field gets `"preview"` at each change of the record (at most one a frame), `"commit"` at the release, `"outside"` (with the last record) on leaving every target, and `"cancel"` after a preview that will have no commit: a release outside the view, Escape, a lost pointer, a release that needs a target and has none, a scrub, a new text. The kit restores nothing: your step keeps what it needs to put back, and takes a `cancel` for a drag it never previewed. A scrub into the middle of a finished drag leaves a preview in the state with no `commit` or `cancel` to come: your step must not depend on one.
- **Declare it on the input:** `<field>: 'preview' | 'commit' | 'cancel' | 'outside'`, with `= 'commit'` if a click sends the same input, and a default for each field only the drag fills.
- Show where the thing would land without moving the targets under the pointer.

> **Correction 2026-12-07 (Ben's ruling, delivery decisions: a drag cancels when released off the page, not off the view):** this paragraph describes the JS kit, which retires and is not changed. In the Rust page a release anywhere in the page's viewport commits, and only one off the page cancels; see kit/bench/VIEWS.md `[gesture.release]`.

**A release outside the view cancels** a drag: a `wb-drag`'s, a Grip's, or a slider's (a bound range input or a panel's slider, whose value from before the drag is then sent as a preview, with no commit). A stacked view is its whole stack, and a view with no frame its whole cell. Previews go on while the pointer is out, and coming back to release commits, so nothing is set by overshooting an edge. Escape cancels a `wb-drag` or a Grip's drag only where keys arrive: Safari sends none while the button is held.

**To send where a person clicked, or the pointer's path** (a drag that paints), declare a `vector` Control and write a custom element: a click sends no pointer position. The host does not hold a sent vector to the Control's `min` and `max`, so the element clamps it.

**With a frame, write geometry once in frame units.** Return one `<svg>` with no `viewBox` and no size. Shapes are in the frame's units, with stroke widths in pixels. Mark every label and every handle with its frame point, `wb-at="<x> <y>"`, and write it around the origin in pixels (`<text wb-at="<x> <y>" dx="<pixels>" font-size="<pixels>">`, `<circle wb-at="<x> <y>" r="<pixels>"/>`): the kit lands it there, keeps it in pixels at any size, and keeps text upright in a stack that mirrors the view. With no frame, the markup is the page's as written (HTML or SVG, your own CSS inline), in the view's cell.

**The kit runs your view.** When a workbench loads, each `render` is called on the snapshots of the run's first frames, and what fails is listed with the view's name and a fix: a throw (`W001`), a result that is not a string (`W002`), markup that is not well formed (`W003`), an enabled Grip with no handle (`W004`), a gesture attribute naming a Grip, a Control, a record field or a param the part does not declare (`W005`), a `render` that is not pure (`W006`), a gesture attribute or framed markup the kit cannot use, or an HTML name in upper case (`W007`), no `render` export (`W008`), a gesture that can send what the host refuses, judged by the host's own event checks on every value the markup can send: a click's `wb-value`, each option of a bound `<select>`, a range or number input's `min` and `max`, a text as long as `maxlength` allows (`W009`), a bound input whose values cannot be listed (`type="file"`, `type="hidden"`; `W010`). A drag is checked the same way: every record each handle can send with each target, in each phase, and a `wb-point` at the frame's corners and center; one that needs a target and has none that completes its record is `W012`, and above 2,000 records for one view the check judges a sample and warns how many it left (`W013`). A `wb-over` that mixes the fields of two record Controls fits no drag (`W005`). It cannot tell that a target can be reached. A fuzz run made from your declarations does the same after every interaction ([page/host/README.md](page/host/README.md#the-generated-fuzzer)). Neither sees pixels: look at the page too.

#### A panel: boxes and text

For a table, a list, readouts, buttons and sliders, declare `panel: "./<file>.js"` in place of `render`, with `label` and `reads` as above. It has no frame, so no `frame`, `fit` or `hits` (`U021`), no Grips, and it is placed in a split or tabs, never a stack. The page draws it at the sizes the kit solves for its cell, and the kit checks it. A `layout` that throws, returns no node or has a mistake while running shows the part's text and says why. Give a list's items a `key`: a scroll position stays with its box by it. Drawings stay `render` views.

```js
// <file>.js, listed in the manifest's "modules"; it imports nothing
export function layout(snapshot, ui) {
  return ui.col({ <prop>: <value> }, ui.text(<string>), <condition> ? <node> : null, ...<list>.map((<item>) => <node>));
}
export const previews = { <state>: { size: [<width>, <height>], snapshot: <snapshot> } };   // sample data, every field the layout reads (ranges too); may be left out, as may size
```

`layout` is a pure function of its snapshot (the one above) and returns a node: `ui.row`, `ui.col` (`gap`, `pad`, `justifyContent`, `alignItems`, `background`, `line`, `scroll`: a box with `scroll` and no `height`, or `height: "fit"`, is `G005`, so give it `height: "fill"` or pixels), `ui.grid({ columns: [<size>, …] }, ui.gridRow({}, <node>, …), …)`, `ui.tabs({ labels }, …)`, `ui.text(<string>, { color, bold, wrap, maxLines, align })`, `ui.button(<label>, { send })`, `ui.slider({ min, max, value, step, send })`, `ui.meter({ min, max, value, tone })`, `ui.space()`, and the pieces on `ui.piece`. Every node also takes `width` and `height` (pixels, `"fit"`, `"fill"` or `{ fill: <weight> }`), `key` and `send` (a `gridRow` has no size). Colors are names: `paper`, `ink`, `dim`, `hair`, `shade`, `accent`, `good`, `warn`, `bad`. A box with `scroll` keeps 8 px at its right for its scroll bar, so what is inside it has that much less width (the pieces `list` and `table` scroll). [panel/README.md](panel/README.md) has each prop, the sizes and the pieces.

**`send`** is data, the same targets a view's gestures send: `{ control: "<input>", value: <record> }`, `{ param: "<param>", value: <value> }` or `{ edit: "arg.<address>", value: <value> }`. A slider leaves out the number it is dragged to: `{ param: "<param>" }`, `{ edit: "arg.<address>" }` or `{ control: "<input>", field: "<field>", value: { <the other fields> } }` (`field` is `value` if left out). Give it the target's own `min` and `max`, and `step` where only some numbers are taken: with no step it can send any number in its range. Over a param, take them from the snapshot: `ui.slider({ ...snapshot.ranges.<param>, value: snapshot.params.<param>, send: { param: "<param>" } })`.

**A panel holds no state.** `layout` keeps nothing between calls, and a press keeps nothing in the panel: only which tab shows, where a box is scrolled and a slider being held are the page's own. A press that changes what the panel draws sends a Control's record that your step keeps in the state, or sets a param. A button's and a meter's `tone` is `"accent"`, `"good"`, `"warn"` or `"bad"`: leave it out for none. In `ui.piece.table`, a column's `align` and `maxLines` apply to a cell given as a string, a number or a bool; a node is placed as it is, with its own props.

**The kit runs your panel** where it runs a `render` view: on the run's first frames when the workbench loads, again on an edited text, and through `wb check`'s play; its previews are laid out too. It lists a throw (`W001`), a result that is no node (`W002`), a layout that is not pure (`W006`), no `layout` export (`W008`), previews it cannot read (`W011`), a mistake in the tree (`G001` to `G009`), a send naming what the part does not declare (`W005`) and a send the host refuses (`W009`). A preview's sends are checked by name only, since sample data is not the run's. The generated fuzz run does not drive panels yet.

**Look at it with `wb preview`**, which needs no browser and, for a panel with previews, no run: it prints each box's place and what does not fit (overflow, clipped, empty, squeezed, unmeasured), each with a fix, and exits 1 while there is one. **A package folder as the target checks no `send`** (there is no part to hold one to): give it a workbench file or an example, or run `wb check`.

```sh
node <kit>/scripts/wb/wb.js preview <target> <view> [--state <name>] [--size <w>x<h>] [--png <file>]
```

#### A custom element: the escape hatch

Declare `element: "<package>-<tag>"` (a custom element under the package's prefix, `U008`) and `module: "./<file>.js"` (the package file that defines it, in the manifest's `"modules"`) in place of `render`; `label`, `frame`, `fit` and `reads` are the same. That module imports, itself or through its imports, none of the package's grammar, UI or runtime module (`K022`): what it draws comes in its snapshot, and what it shares with them goes in a module of its own. The host creates the element once and sets its `snapshot` property; write the setter so it never throws. Everything the kit does for a `render` view is then yours to write: drawing, keeping the page current without losing a drag, the frame rule, and the events. The kit's own element is built on this same protocol.

**What the element sends.** Four `CustomEvent`s, bubbling from the element. The host checks each against the declarations of the view's own part, and stamps it (a `render` view's gestures become these same events, under the same checks):

| Event | `detail` | The host does |
|---|---|---|
| `wb-control` | `{ control: "<input>", value: <record>, phase?, time? }` | checks that the Control is the view's own part's (`N013`; one the workbench file took away is dropped), and the record against the Control's seam and its declared range (`N012`); logs a `control` input |
| `wb-param` | `{ param: "<param>", value, phase? }` | checks it against the param's declaration, logs a `param` input, writes the literal back on commit |
| `wb-edit` | `{ to: "arg.<address>" \| "param.<name>", value, phase? }` | rebuilds with the argument overridden: the Program is built as if its text held the value, so every check the text would meet applies; writes back on commit |
| `wb-grip` | `{ grip: "<grip>", index?: <n>, at: [<x>, <y>], phase }` | computes the Grip's value from the point, clamps it to the target's range, previews or commits as `wb-edit` does; `phase: "cancel"` drops the drag |

`phase` is `"preview"` or `"commit"` (the default); `wb-grip` also takes `"cancel"`. Any other phase on a `wb-control` or a `wb-grip` is refused (`N012`). `time` is the `timeStamp` of the DOM event that caused the send, which the host maps onto the run's time; a view never reads a clock or stamps anything. A view that lets a person pick a thing or takes the pointer sends a Control's record: declare the Control.

**A `wb-control` preview reaches the Event input**, as a commit does: both are logged as the Control's input and go over the wire that carries the Control, and the record does not say which phase sent it. So a drag that sends previews plays while the pointer is down, and a bound input's last value is sent twice (its last preview, then its commit). Both count toward the Control's `perFrame` ([define/README.md](define/README.md#defineui), "The kinds"). What waits for the commit is the write-back of a Control with `to`. A Control with no input of its name (it must have `to`) reaches no input: its preview previews its target.

**Which Controls a view reaches.** Only its own part's: `control` is a name the part's UI declares under `controls`, as it is declared there. A Control with `to` or `each` is the part's own, so two parts of one package each have theirs and a view reaches only its part's. Any other Control with an input is the part's own too, played from the page with no wire written, unless the workbench file [shares it between parts](workbench/README.md#the-page); the view names it the same way either way. A name the UI does not declare, another part's Control by its page name (`"<part>.<control>"`) included, is refused with `N013`, which names the view's part and what its UI declares. A send to a Control the part declares and the workbench file took away (its input is hidden, or fed by another part's output or Control) is dropped: nothing is logged and nothing is refused, and the load check says nothing of it. Send such a Control as you would any other.

**A record is checked, never clamped.** A `number` Control's `value` must be inside its declared `min` and `max` (the ends included), and a `text` Control's `value` at most `max` characters, counted in code points (256 when it declares no `max`). A record outside is refused with `N012` and nothing is logged, so clamp in the element before sending. (A Grip is different: the host computes its value and clamps it.)

**Grips.** A Grip stays a declaration (`kind`, `at`, `to`); a view with a frame draws the handles. The snapshot's `grips` are the Grips whose points are in the view's frame (a UI whose views draw in more than one frame says which with the Grip's `frame: "<frame>"`). Put a handle at each `at`. When a drag begins, send `wb-grip` with the pointer's place in the frame and `phase: "preview"`; send one for each move; send `phase: "commit"` at the release. The first event of a drag is where the drag starts from, so send it at the pointer's down. A `commit` alone is a whole drag from the Grip's own point. A drag that ends with no commit (the pointer's capture is lost, the person presses Escape, which Safari does not deliver while the button is held, or lets go outside your element, as the kit's own views treat it) sends `phase: "cancel"`, which needs no `at`: the host drops the drag and its preview, the part is as it was before the drag, and nothing is written to the text. Send it whenever a drag you began will get no `commit`: a drag left held shapes the next gesture on that Grip. The host itself drops a held drag when the part's text or record changes other than by that drag, and on a scrub; the next `wb-grip` then begins a new drag, and a `cancel` with no drag held does nothing. Each preview comes back as a new snapshot while the pointer is still down: an element that redraws its handles on every snapshot keeps the drag (and the pointer's capture) on something it does not replace.

**The frame rule, by hand.** A view that declares a frame lands that frame's points on its element's box: `extent.min` at the top left, `extent.max` at the bottom right, linearly. The rule fixes **where a point lands and nothing else**: text, stroke widths and handle sizes are CSS pixels, so they read the same in a box of any size. A stack places views by this rule, and a Grip's point means nothing without it. One way that measures nothing:

```html
<svg width="100%" height="100%">                              <!-- no viewBox: its units are CSS pixels -->
  <svg viewBox="<min-x> <min-y> <width> <height>" preserveAspectRatio="none" x="0" y="0" width="100%" height="100%">
    <<shape> … vector-effect="non-scaling-stroke"/>           <!-- the picture: points in frame units, stroke widths in pixels -->
  </svg>
  <text x="<percent>%" y="<percent>%" font-size="<pixels>">…</text>   <!-- a label or a handle: placed by percent, sized in pixels -->
  <circle cx="<percent>%" cy="<percent>%" r="<pixels>"/>
</svg>
```

A frame point's percent is `(<x> - <min-x>) / <width> * 100` (and the same down). The pointer's place in the frame, for `wb-grip`, is the pointer through `getScreenCTM().inverse()` of an element inside the nested SVG. Do not put text in the nested SVG: it would be sized in frame units, a few pixels high in a small box and huge in a frame a few units wide.

**The host sizes a view.** Make the element fill its place (`display: block; width: 100%; height: 100%`) and set no `aspect-ratio` and no pixel size on it. The place of a view with a frame has the shape of the frame's extent, as large as fits the view's cell of the layout. A view with no frame has its whole cell, whose width and height are both set, so a panel of a fixed shape can fit itself with `max-width: 100%; max-height: 100%`; what is taller or wider than the cell scrolls in it, with nothing to declare. The cell's scroll position stays across snapshots, and so does that of a scrolling element of the view's own for as long as the element is kept (a `render` view: [view/README.md](view/README.md#the-update-in-place)). What scrolls in the cell scrolls whole: a header or a side column that must stay in sight needs the view's own scrolling element or CSS. A view with a frame that is taller than its cell is fitted whole, and so shrinks, unless it declares `fit: "width"`: its place is then the cell's whole width at the extent's shape, and the cell scrolls down (a tall page). No `fit` makes a framed view scroll sideways. `fit` takes `"cell"` (the default) or `"width"`; anything else is `U021`. While a pointer is held on a view, its place and `frame.extent` stay as they were at the press, so a drag that changes the extent does not move the view under the hand; `state` and `grips` are current, and the view is fitted again at the release. So draw from `state` (a page's own size included), and take only the box from `frame.extent`.

**`layout`.** `tabs(<view>, …)`, `split("row" | "column", [<fraction>, …], <view>, …)` (one relative size per item) and `stack(<view>, <view>, …)` (one box, the first view at the bottom, every view with a frame), over your views' names and the generated views' names (`GENERATED_VIEWS`: `editor`, `diagnostics`, `controls`, `params`, `readouts`, `traces`, `state`, `text`). With views and no layout, the views are shown in tabs. A malformed one is `U022`. A workbench file places views of several parts with a tree of its own, by handle ([workbench/README.md](workbench/README.md#the-page-tree)).

**`hits`: what a stacked view takes of the pointer.** `"marked"`, what a view has when it says nothing: only its marked elements (a Grip, a drag and, while it is held, the view's targets, a Control, a native control or link) take the pointer, and elsewhere it reaches the view beneath. `"all"`: the view takes every hit in its box; write it when a click anywhere on your view means something. `"none"`: it takes no hit, its marked elements included. Anything else is `U021`. The page applies it to each stacked view; a stack item's own `hits` in the workbench file wins over yours.

The codes are `UI_VIEW_CODES` in [define/codes.js](define/codes.js) (`U021` a malformed view: among them one with both `render` and `element` or neither, a `render` file that does not export `render`, and a `fit` or `hits` that is none of its words; `U022` a malformed layout, `U023` a read's result).
## `defineTool`: a package that is a tool

A **tool** is a package that shows facts about the workbench itself and acts on it: no Dialect, no Grammar, no Program, no run. Its views are always [panels](#a-panel-boxes-and-text).

```js
import { defineTool } from "kit/define";

export const <tool> = defineTool("<name>", {      // <name>: the package's name; the export's name is free
  reads: ["<fact>"],                              // what its views are handed; may be left out
  acts: ["<action>"],                             // what they may do; may be left out
  views: { <view>: { panel: "./<view-file>.js", label: "<label>" } },   // label may be left out
});
```

Its manifest (`wb-package.json`) has `entry: { "tool": "<name>.tool.js" }` in place of `dialect`, `grammar`, `ui` and `runtime`, and `modules` is the panel files. It has no `examples`, `refusals`, `tests`, `foreign` or data files it reads (it may still have a license), so **every view needs at least one preview**, and previews are all that is checked of it: each `snapshot` holds exactly the facts the tool reads.

| Fact | Is |
|---|---|
| `diagnostics` | a list of `{ source, code, severity, message, fix?, file?, line?, text }`; `severity` is `"error"` or `"warning"`; `source` is a label to group by; `line` counts from 1 in `file`; `[]` when nothing is wrong. The list is in the kit's order: what the page or a tool reported, then the package tests', then the load's, then the run's. `text` is the entry as the kit prints it in one string |

| Action | `with` | Does |
|---|---|---|
| `reveal` | `{ file, line }`, both required | the editor shows that line of the workbench file |

`layout(snapshot, ui)` gets the facts as the snapshot's keys: `layout({ <fact> }, ui)`. A node acts with `send: { act: "<action>", with: <data> }`, the only `send` a tool's view takes; a part's view takes no `act`. Give no `send` to what cannot be acted on (a diagnostic with no `file` or no `line`).

A workbench file imports the tool by its export's name and places a view; it is no part, is never called, has no ports and is not stacked:

```js
import { <tool> } from "<package>";
// …
  .show({ dir: "row", items: [
    { share: <n>, cell: <part>.view.<view> },
    { share: <n>, cell: <tool>.view.<view> },
  ] });
```

`wb preview <package folder> <view>` prints each preview with no run.

## Seams: ports, frames and inputs

A package that others may compose with declares what it **offers** and **accepts**, in seam types every package shares ([seam/README.md](seam/README.md)): `f64` `bool` `str`, a quantity `f64@<frame>`, a point `point2@<frame>` (or a 1-D position `point1@<frame>`, such as a temperature), a vector `vec2@<frame>` (or untagged `vec2`), a rate per second `vec2@<frame>/s` or `f64@<frame>/s`, an enum `'<value1>' | '<value2>'`, a record `{ <field>: point2@<frame> }`, `list<T, <max>>`, and `Event<{ … }>` (the records one step produced). `<frame>` is one of your own frames, or the kit's `s` (seconds). You never name another package: a composer wires your ports to a stranger's.

```js
frames: {                                         // the spaces and units you measure in; different packages' frames never unify by name
  <frame1>: { dims: <dims>, note: "<what the axes are and where the origin is>",
          extent: (record) => ({ min: [<…>], max: [<…>] }) },   // optional: one number per dim
},                                                // the kit's s (seconds) needs no declaring: f64@s
edges: (record) => [{ from: "<frame1>", to: "<frame2>", scale: <scale>, offset: <offset> }],   // optional: between your own frames; numbers from your spec
ports: {
  out: {
    <event-port>: { seam: "Event<{ <field>: point2@<frame1> }>", note: "<what one record means>" },   // no from: a runtime pushes it
    <port1>: { seam: "point2@<frame1>", from: (s) => [s.<x>, s.<y>], note: "<what it is>" },
    <port2>: { seam: "f64", from: "<state field>", note: "<what it is>" },        // from: a path into state, or a value lambda
  },
  in: {
    <event-in>: { seam: "Event<{ <field>: point2@<frame2> }>", note: "<what receiving one does>",
              delivery: "reliable",                       // the default; or { keepLast: <n> }
              record: { name: "<name>", slots: ["<slot>"] } }, // those slots' lambdas read the record as <name>.<field> after <name> != null; no other lambda may
    <event-in2>: { seam: "Event<{ <field>: point2@<frame2>, <field2>: f64 = <v> }>", note: "<…>" },   // <field2> has a default (below)
    <value-in>: { seam: "f64@<frame2>", default: <v>, note: "<what it controls>" },   // or required: true
  },
},
inputs: { object: "<Inputs>", name: "<name>" },   // value inputs, read as <name>.<value-in>: declare objects.<Inputs> empty and globals.<name>: "<Inputs>"
```

**Port families: ports that follow the Program.** A port may have members, one port for each name the Program declares or each input it names:

```js
ports: {
  out: {
    <port1>: { each: "<ns>", seam: "Event<{ <…> }>", note: "<what one record means>" },   // one per name declared in <ns>
    <port2>: { to: "<ns2>", note: "<what is sent>" },                                      // one per input named of a Program held in <ns2>
    <port3>: { seam: "<seam>", declared: (record) => <value>, note: "<what it is>" },     // not a family: a value known when built
  },
  in: { <port4>: { each: "<ns>", seam: "<seam>", default: <v>, note: "<what it controls>" } },   // or required: true; an Event seam takes delivery
},
```

- **When an input should be a family.** An input takes one wire (S112), and a workbench file can neither merge two wires nor add an input to your package. If a composer may feed what an input takes from more than one source (two parts of one package, say), declare it `each: "<ns>"` rather than as one port, and give your Grammar a slot that declares the names, `<slot>: { kind: "decl", args: [name("<ns>")] }`. The composer declares one in your Program for each source, and your step reads each as `inputs.<port4>.<name1>`.
- **`each: "<ns>"`** names a namespace a `name("<ns>")` or `program("<ns>")` of your Grammar declares, not one scoped `within`. A Program that declares `<name1>` there has `<part>.out.<port1>.<name1>`; one that declares nothing has no member. Every member has the port's `seam`, `note` and `default` or `required`. A family is an Event output, an Event input or a value input; a value output with members is not built. No lambda reads a family's input (no `record`, no `type`).
- **`to: "<ns2>"`** names a `program("<ns2>")` namespace with a `handle("in", …)` place; every such place takes `kind: "event"` and one input (D031). You get one Event output per distinct input you name, `<part2>.out.<port2>.<part>.<input>` (`.<part>.<port>.<member>` for a family's input), with that input's seam: write no `seam`. An input with a field tagged with a frame other than `s` cannot be named there (B022). Check what the author wrote against `ctx.programs.<part>.in.<input>.fields`. **Naming an input sends nothing.**
- **A member's handle exists once the Program has the member.** Take it after the call that declares or names it, or it is B003, as a misspelled member is. Reading it as a value is S301.
- **`declared`** replaces `from` on a value output: a function of the built record, as `extent(record)` is, needing no `state` and no runtime. What it returns must fit the seam (D027). It is how your language says what another language's check may read of your Program.

- **A note is required** on a tagged, Event, family or declared port: it is what a composer reads to decide what to wire (D024).
- **An Event input is never required.** `default` and `required: true` belong to value inputs, and either one on an Event input is D028. Left unwired it is no error: the workbench builds and your step reads no records from it. One that a Control of your UI plays is never left unwired: the page plays it unless the workbench file feeds or hides it.
- **Pairing.** A port's local type must have its seam's structure: a `point2@<frame>` output's state is a `vector(2, "f64")`, a record a `struct` with the same fields (D027). An output lambda may build a point or vector as an array literal of exactly its dims. A `point1` pairs with a plain `f64`. An input's point or vector reads as your one `vector` type of its dims; with several, say which with `type: "<vec>"` on an input a lambda reads: a value input, or an Event input with a `record`. An Event input with no `record` takes no `type` (D024).
- **A default for an Event input's field.** Write `<field>: <type> = <value>` in the input's record (a number, `true` or `false`, a `'string'`, or a list such as `[0, 1]` for a vector) when a producer may not have the field. A wire from a producer whose record lacks it fills your default into every record, already in your frame; a producer that has the field gives its own value. A field with no default must come from the producer (S202). Only a top-level field of an Event input's record takes a default; one elsewhere, or one that does not fit its type, is D028.
- **Triggers.** A Grammar names an input with `ref("in")`, checked by name (B003, with a did-you-mean); `ref("in", { kind: "event" })` takes only Event inputs, `{ kind: "value" }` only value inputs.
- **Handles.** Every builder has read-only `.out.<port>`, `.in.<port>`, `.frame.<frame>` and `.param.<param>` (a param the Program declares), which a workbench file passes to its calls ([workbench/README.md](workbench/README.md)). So no slot or child construct may be named `out`, `in` or `frame` (D031). A param slot named `param` stays callable: `.param("<param>", { value: <value> })` declares one, and `.param.<param>` names it.
- An output lambda's result, `extent(record)` and `edges(record)` are checked when an example lowers (D027, D030), at your `defineDialect` line.
- **A picture is not a port.** A port carries data: a list of boxes, outlines, a prescription, a point. The package that shows it draws it in its own view (Views, above).
- **Data files.** A package file whose name does not end in `.js` is data, never imported. Name each one your Dialect reads, by its path in the package, in `files: { <name>: { kind: "<text | json | csv>", path: "<path>", note: "<what it holds>" } }` (D034). List each in the manifest's `files` (`node <kit>/scripts/pkg/hash.js <package>` does). The loader checks each file is there and decodes as its kind (K017, K018): [package/README.md](package/README.md) ▸ Data files.
- **License.** A manifest may declare `"license": "<SPDX expression>"`, and then holds that license's text in a file named `LICENSE` at the package root, listed in `files` (K002, K004). Leaving it out reserves all rights. Which license is its owner's choice, not yours: add one only when asked. [package/README.md](package/README.md) ▸ License.
- **Putting packages together** is a workbench file's job: read [workbench/README.md](workbench/README.md) when you wire parts, relate frames, rename record fields, stack views or break a cycle. It is one Program file in the kit's own language:

  ```js
  import { workbench, page } from "kit/workbench";
  import { <builder1> } from "<package1>";
  import { <builder2> } from "<package2>";

  export default ($) => {
    const <part1> = <builder1>("<part1>").<…>;
    const <part2> = <builder2>("<part2>").<…>;
    return workbench("<name>")
      .part(<part1>).part(<part2>)
      .edge(<part1>.frame.<frame1>, <part2>.frame.<frame2>, { scale: <n>, offset: [<x>, <y>] })
      .wire(<part1>.out.<output>, <part2>.in.<input>)
      .hide(<part1>.in.<control>)                                     // only to take a Control away; every other one the person plays with no wire
      .show(<part2>);
  };
  ```

  A wire is checked field by field against both seams. Its options, each optional and all data: `{ rename: { <producerField>: "<consumerField>" }, set: { <consumerField>: <value> }, delay: true, overflow: "<keepLast | keepFirst>" }`. A wire into a param, `.wire(<part1>.out.<output>, <part2>.param.<param>)`, takes none: the run sets the param between instants. `.edge` relates your frames (also an anchor, or one word for a whole extent: `"fit"` keeps the first's aspect, one scale, centered; `"stretch"` takes a scale per axis, so it covers the whole of the second's), `.clock("none")` says nothing animates, and `.show` takes what the page shows.

## Wiring and running a port family's members

A family (Seams, "Port families") does nothing until a workbench file wires its members ([workbench/README.md](workbench/README.md#port-families)). Holding a Program wires nothing, and naming an input sends nothing:

```js
return workbench("<name>")
  .part(<part>).part(<holder>)                                        // every Program a member names is a part
  .wire(<holder>.out.<port2>.<part>.<input>, <part>.in.<input>)        // a `to` member, to the input it names or any other that fits
  .wire(<part>.out.<port>, <holder>.in.<port4>.<name1>)               // into a member of an input family
  .wireEach(<holder>.out.<port2>, { <wire options> })                 // each remaining member of a `to` family, to the input it names
  .leave(<holder>.out.<port2>.<part>.<input2>)                        // a member that goes nowhere, on purpose
  .show(<holder>);
```

A member takes the checks any port takes (a required input member no wire feeds is S113). `.wireEach` skips a member that a `.wire` starts from or a `.leave` names, and the order of the three calls does not matter. A `to` member that no line covers is a warning (S126): the workbench still runs, and nothing is delivered from that member.

In the runtime, a family is grouped by member ([run/README.md](run/README.md), "Port families"):

```js
step(state, { record, events, inputs }) {
  events.<port1>.<name1>.push({ <…> });                              // an `each` family: by the declared name
  events.<port2>[`${<h>.part}.${<h>.name}`].push({ <…> });            // a `to` family: <h> is a handle's record form, from your record
  inputs.<port4>.<name1>                                             // an input family: the value, or an Event input's records
  <…>
},
events: { out: { <port1>: <max>, <port2>: <max> }, in: { <port5>: <max> } },   // each max is per member, per step
```

- `events.<port>` and `inputs.<port>` of a family hold one entry per member of the Program in force and no other key. A push to a name that is no member stops the part (N018), as a push past a member's max does (N002).
- A `to` member that names a member of an input family has a third part: when `<h>.member` is there, the key is `` `${<h>.part}.${<h>.name}.${<h>.member}` ``.
- Into a `to` member, push the fields your Program's author gave: the kit fills a field you left out from the named input's default, and refuses a record that does not fit that input (N002).
- A lambda cannot read a family's input: hand a Kernel what it needs as an argument.
- A `declared` output on a wire is read from the Program's record, with no step of its part.

## A runtime: `defineRuntime`

A package that runs (alone or composed) names a runtime module in its manifest's `entry.runtime`: plain JavaScript over your Dialect's `state`, which the kit's scheduler ([run/README.md](run/README.md)) steps.

```js
import { defineRuntime } from "kit/define";
import { <builder> } from "./<file>.grammar.js";

export const <runtime> = defineRuntime(<builder>, {
  clock: (record) => ({ tick: <seconds> }),                 // or { frame: true }, or { demand: true }. <seconds>: the step length your spec wants
  init: (record, ctx) => ({ <field>: <initial>, … }),       // a state that fits your Dialect's state
  step(state, { T, dt, record, kernels, inputs, events, rng, files }) {   // init's ctx has no T, dt, inputs or events; it has files
    kernels.<slot>(<instance>, <what inputs.<event-input> gave>);   // the part's own lambda by slot; any by id: kernels["<construct>.<slot>"]
    kernels["<construct>.<slot>.<name>"](<instance>);         // a call that declares a name (.<slot>("<name>", …)), by that name
    // …
    for (const <rec> of <records>) events.<event-port>.push(<rec>);   // an Event output is pushed, never kept in state
    return { ...state, <field>: <next> };                     // a new state: never change the one you are handed
  },
  events: { in: { <event-input>: <max> }, out: { <event-port>: <max> } },   // each Event port's most records per step: in, what one step takes; out, what your step can push at most
});
```

- **`clock(record)` gives a clock for every record that builds.** A throw, a tick that is not above 0 or any other answer is the workbench check's S128, at the part's `.part`. A Program value the clock reads needs a fallback, or the Program must be given one that works.
- **`step` returns the next state** and keeps no other memory: no module-level variables, no `Math.random` (use `ctx.rng`), no clock. The state must fit your Dialect's `state`, with the fields the Program declares (N002). A field the Program does not declare in the extensible struct is N003, in any run. A development run also freezes the state and runs each step twice to check (N003). Read a Program's declarations from `record` (`record.<decls>`) to carry its fields from step to step.
- **`ctx.params.<name>`** is a param's value now, which a slider or a wire may have changed. Read it there: `record.params.<name>.value` is only what the record was built with, and reading it for the current value fails silently.
- **`ctx.inputs`** holds each value input converted into your frames, and each Event input's records since your last step, in order. Each record carries `<record>.$T`, the instant in seconds its producer sent it at: read-only, and not among its keys. `ctx.globals` is what your lambdas' globals read: set an Event record's name, `ctx.globals.<name> = <record>`, before calling a lambda that reads it, and `ctx.globals.<name> = null` before calling one of those slots without a record (a spawn by rate, say). A lambda in a slot listed in `record.slots` reads the name as possibly null, so it checks first, `if (<name> != null) { … <name>.<field> … }` or `if (<name> == null) return;`; an unchecked read is L008.
- **`ctx.kernels`** holds each lambda by its id: `<instance>.<slot>`, with `#<n>` unless the slot is `once` (`<n>` counts the calls of that slot, from 0). That id is the stable one. A call whose slot declares a name (`.<slot>("<name>", …)`) is also there as `kernels["<instance>.<slot>.<name>"]`, the same function. The part's own lambdas are there by slot name alone too (`kernels.<slot>`). `Object.keys(ctx.kernels)` lists the ids only.
- **`ctx.files.<name>`** is a declared data file (Data files, above) by the name your Dialect gives it, in `init` and in `step`, deeply frozen: a `json` file is its parsed value (the object or array itself), a `text` or `csv` file is its text, which your code parses.
- **Every Event port needs its max** in `events` (D033). The workbench's check sizes each queue from the maxes and the clocks, and refuses a reliable wire that could overflow (S116).
- **A Control is an Event input.** A person plays a part through the Controls its UI declares, each named by the Event input it plays (`defineUI`, Controls): a buttons Control sends a record each time a button's held state changes, a `triggers` Control one per note on and off, a number one per change. There is no other way in, so keep the last record in your state to know what is held now. In a workbench file, as played alone, the page plays it with no wire written; a file writes a page wire only to share a Control between parts or to settle a key two parts claim ([workbench/README.md](workbench/README.md#the-page)). A runtime reads the package's data files as `ctx.files.<name>`.
- **An example runs alone** (a preset, a test), so no wire feeds its value inputs. A `required` one reads its seam type's zero there (`0`, `false`, `""`, zeros for a vector or point, an empty list, a record of its fields' declared defaults or else zeros), with the warning S113; an enum has no zero, nor has a record with an enum field that has no default, so give such an input a `default` instead. A workbench file still refuses an unwired required input. A Program whose name no part may have (`page`, a generated view's name, a name that is not an identifier) plays as a part with a safe name, with the warning H017: `ctx.part` is that name, while lambda ids stay `<program>.<slot>`.
- **Testing it** (optional: [package/README.md](package/README.md) ▸ Tests). A test is data in your manifest, not code: the kit runs one example alone, sends your records, and checks what you expect.

  ```json
  "tests": [
    { "name": "<test>", "example": "<example>.js",
      "inputs": [ { "T": <seconds>, "in": "<input>", "value": { "<field>": <value> } } ],
      "expect": [
        { "at": <seconds>, "state": { "<path>": <value> } },
        { "at": <seconds>, "output": "<value output>", "value": <value> },
        { "events": "<output>", "from": <seconds>, "to": <seconds>, "records": [ { "<field>": <value> } ] },
        { "diagnostic": "<code>" }
      ] }
  ]
  ```

  - A member of a port family is `<port>.<member>`, in `"in"` and in `"events"`; a member of a `to` family is `<port>.<part>.<input>`.
  - A record is in your input's own seam, as `ctx.inputs.<input>` reads it; a field with a default may be left out. It reaches your step at the first instant at or after `T`, with `$T` equal to `T`.
  - `<path>` names a state value as checkState does (`<field>.<field>`, `<list>[<i>]`) or `<list>.length`, and `at` reads the state after every instant up to it. `output` reads the value a wire would read from a value output.
  - A run error you don't list fails the test (H007); an expectation not met is H006, naming the test, the instant, what was expected and what came.

## Checking and showing: `wb check`, `wb show`, `wb help`

```sh
node <kit>/scripts/wb/wb.js check <target> [--for <seconds>] [--seed <n>] [--json]
node <kit>/scripts/wb/wb.js show <target> [--json]
node <kit>/scripts/wb/wb.js preview <target> <view> [--state <name>] [--size <w>x<h>] [--png <file>]   # a panel view: Views ▸ "A panel"
node <kit>/scripts/wb/wb.js help <topic or CODE>
```

`<target>` is a workbench file `<workbench>.js` (its packages in folders beside it), a package folder `<package>`, or one of its examples `<package>/<example file>`.

- `check` loads it, builds each package's examples and refusals, runs its tests, then plays the workbench file and each example (a fault can show only in a play), with no inputs and no browser. Exit 0: no error (a warning alone does not fail it); 1: an error, a target that does not build included. Its last row says what was not run. A package with no runtime is built and not played.
- `show` prints what there is by the address a workbench file and `--state` and `--tap` take: each part's ports with their seams (`<part>.out.<output>`, `<part>.in.<input>`; a family member `<part>.out.<family>.<member>`), `<part>.param.<param>`, views, Controls and wires with their conversions. To check where things land: each part's `<part>.frame.<frame>` with its dims and extent, the frame each view draws in, every edge (`edge <part>.frame.<frame> → <part2>.frame.<frame2>`, with its scale and offset and where it is from), and for each stacked view its box in the bottom view's frame and its `hits` (`stacked <part>.view.<view>`). For a package folder: its ports, Controls, views, examples and tests.
- `help <CODE>` says what a diagnostic's code means, and `help workbench` where a workbench file's reference is.

**A package you edit must be hashed again.** Its manifest, `wb-package.json`, lists the hash of every file, and a file changed since is refused (`K006`; a file added, `K005`; one gone, `K004`). After any change to a file of a package, run `node <kit>/scripts/pkg/hash.js <package>`: it rewrites the manifest's `files` from what the folder holds and keeps every other field.

## Playing a workbench: `wb run`

```sh
node <kit>/scripts/wb/wb.js run <workbench>.js [--for <seconds>] [--seed <n>] [--input '<T>:<address>=<json>'] [--state[=<part>]] [--tap <part>.out.<output>] [--at <T>] [--json]
```

Run it from any folder; `<kit>` is the kit's folder. `<workbench>.js` is a workbench file, with each package it imports in a folder beside it named as it is imported. It loads and builds them as the page does (only the files each manifest lists), plays 4 seconds of workbench time (or `--for <seconds>`) with no browser, sending only what `--input` says, and writes nothing. A test (above) plays one example alone, so this is the check of what happens between packages. The rows, in order:

```
<package>/<file>:<line>: <code> <part> at T=<time>: <message>
  fix: <remedy>
stopped   <part>   at T=<time>  <code>
running   <part2>
not run   <part2>.view.<view>   custom element: only a browser runs it
played <seconds> s, seed <n>, no inputs: <count> error, <count2> view not run   # or <count> inputs
```

A diagnostic about a family member names it, `<part>.<side>.<port>.<member>` (`<side>` is `out` or `in`), in the place of `<part>` above; a warning's row says `warning`; a place is left out where there is none. `--json` prints one line instead: `{"ok":true,"result":<report>,"warnings":[]}`, the report holding `diagnostics` (each with `code`, `severity`, `message`, and `fix`, `file`, `line`, `part`, `port`, `member`, `T` where it has them), `parts`, `views` and `played`; when the workbench does not build or the run takes too long, `ok` is false with an `error`. Exit 0: played with no error; 1: an error was found; 2: bad invocation, or an `--input` that cannot be sent; 3: gave up after `--wall-guard <seconds>`; 4: the file cannot be read or does not build; 5: `wb` itself failed. Custom element views are not run, so what only they do wrong is not found here.

**To send it something** (without it nothing that waits for a person happens):

```sh
--input '<T>:<part>.in.<input>=<json>'      # to an Event input that no wire feeds
--input '<T>:page.out.<part>.<control>=<json>'  # to a page Control, as a person plays it (a shared one: page.out.<control>)
--input '<T>:<part>.param.<name>=<value>'       # a param, as its slider sets it
--input '<T>:<part>.arg.<address>=<value>'      # one literal argument of a Program's call, as a Grip's drag edits it
```

- `<T>` is seconds or `<n>/<d>`; `<json>` is one record in the seam `wb show` prints for that address (an input's fields with a default may be left out; a keyed Control's record has its `key`). Give the flag once per record, value or edit: they arrive in stamp order, those at one stamp in the order written, and each is judged under what the earlier ones made (a param's new range, an element a longer list added).
- `<value>` is the value itself as JSON, not a record: a number, `true` or `false`, a string in double quotes, or an argument's list. Put the whole flag in single quotes. A param is held to its declared type, `min`, `max` and `options`; a param a wire sets is refused.
- `<address>` is an [Argument address](#targets-and-grips). The argument must be a literal the page could write back (H011 otherwise) and the value one its Grammar takes. The part is built again as if your file held the value, with every earlier edit of that part, so its `init` runs again; a param you set earlier whose declaration the edit changes takes what it now declares. This is how to see what a design change does without editing the file.
- An input a wire feeds takes nothing else: when the wire is from the page (an automatic one too), send to the Control, in the Control's seam; `wb show` prints its name. A value input takes no `--input`.
- With no `--for`, a `<T>` past 4 s is played to; past a given `--for` it is refused. A workbench with clock `"none"` runs the instant at 0 and one at each `<T>`.
- A Control with a `to` sets what it writes, as its release does (`wb show` prints `writes <part>.param.<name>` or `writes <part>.arg.<address>` after it): the param or argument is changed in the run, and your file is not. One that also has an input of its name sends its record there first. One with no input is `page.out.<part>.<control>` too, and its record is `{"value": <value>}` (a keyed one's, with its `key`). Under a keyed Control `wb show` prints a `key` row for each instance, with what that one writes.
- A package's tests take records for Event inputs only: no param and no edit.
- What cannot be sent is exit 2, saying why and what to write instead.

**To see what the run did** (a clean play does not show that anything arrived or was computed), ask for it. The rows come after the parts and before the last row:

```
read      at T=<T>: every instant at or before it
<part>.<field>              <value>
<part>.<list>[<n>].<field>  <value>
text      <part>
  | <the Dialect's text(state)>
tap       <part>.out.<output>: <count> records by T=<T>
<part>.out.<output>  T=<T2>  <record>
<part2>.out.<output2>       <value>
```

- `--state` gives every part's state, `--state=<part>` (which may be given again) one part's: a row per field, as `<part>.` and the path a test's `state` reads (above), then the part's text view. A stopped part's last state is marked.
- `--tap <part>.out.<output>`, which may be given again: an Event output gives each record the part pushed with the instant it pushed it (not when the other end took it: read that part's state for what arrived); a value output gives its value. A family member is `<part>.out.<family>.<member>`.
- `--at <T>` (seconds, or `<n>/<d>` as rows print an instant) reads there, after every instant at or before it; without it the read is where the play ends. The diagnostics are still the whole play's, and an `<T>` past it is played to when `--for` is not given.
- A part or output there is not is exit 2, listing those there are. Long reads are cut in the rows, which say so; `--json` has all of it, under `read`.

## A Program

```js
import { <builder> } from "../<file>.grammar.js";
const <helper> = (<x>) => <body>;                // a top-level arrow: lambdas may call it
const <CONST> = <value>;                         // top-level plain data: lambdas may read it

export default ($) => <builder>("<name>")
  .<param>("<p>", { value: <v>, min: <min>, max: <max> })
  .<slot2>("<text>")
  .<slot1>("<name1>", { <field>: … })
  .<child>("<name2>", "<ref>")
    .<slot3>("<text>", (<r>) => <helper>(<r>.<field>))
    .<slot4>((<r>) => <r>.<field> > <CONST> && <r>.<field> < $.<p>)   // $.<p> in a lambda: read at run time
    .<slot5>("<column>")
    .<slot6>($.<p>);                             // $.<p> at build time: the param's plain number
```

The exported function runs once, at build time; its lambdas run later. Read [docs/params.md](docs/params.md) when your language has params or build-time code branches.

**A file with several Programs.** When your Grammar takes a Program (`program("<ns>")`), one file opens several:

```js
import { <builder> } from "<package>";
import { <builder2> } from "<package2>";

export default ($) => {
  const <part> = <builder2>("<part>").<…>;
  return <builder>("<name>")
    .<slot1>(<part>)
    .<slot3>(<part>.out.<port>, <part>.in.<port>, { <…> });
};
```

- **The file's Program is the one the function returns.** Every other Program the code opens must be handed to a `program()` argument of the returned Program, or of a Program handed to it in turn; one that is not is B020, naming it and the slots that take a Program. A Program that is handed over and refused there (B002, B004, B006) is that refusal, not B020. In a `oneOf`, a `handle()`'s `kind` picks the form; forms that differ only in `of` (or two `ref()`s of two `program()` namespaces) are D011. Where no Program of the file has such a slot, a second Program is B016, as before. Each Program of a file has a name of its own (B002).
- **`$` is the returned Program's params**, and a lambda reads its own Program's `$`, as before. Build-time code may not read a held Program's param (B021): set what the held Program needs with a literal. A file of several Programs whose build-time code reads `$` runs that code again once it knows which Program is returned, and only that run judges the reads, so keep the code free of side effects.
- The file's top-level `const`s and helpers are visible to every Program's lambdas.
- **Holding is not running.** A held Program is built, checked and lowered; your runtime is not handed it and nothing steps it. The build gives each held Program's own record beside yours: `run` returns `{ record, diagnostics, programs: { <part>: { dialect, record } } }`.
- **An Argument address** ([grammar](#targets-and-grips)) of a held Program's call is that call's own (`<tag>.<slot>#<n>:<i>`); when two Programs of the file have a call at one address, write the Program's name and a slash first: `<part>/<tag>.<slot>#<n>:<i>`. `siteOf(<record>, "arg.<address>")` counts a call's place across every Program of the file, so `calls` is above 1 when one line made calls in two of them. On the page, a view, Grip or Control of the returned Program may target such an address, and the edit is written into the held Program's call.
- **A Grammar with no param slot has no `$`:** build-time code that reads `$.<name>` in such a file is B003, saying the language has no params. A read before any Program opens knows no language, so it gets the ordinary B003, whose tip says that such a language takes the value as a literal.

A lambda sees only its parameters and locals, the Dialect's globals, intrinsics and library, `.fn` and `.const` units, `$`, and the file's top-level `const` arrows and plain data. The Runtime Subset has `if`, ternaries, bounded `for` loops, strings, arrays (`[...a, ...b]` concatenates lists, the max being the sum) and `**`, but no `while`, `new`, template literals, `?.` or spread anywhere else. Read [docs/lambdas.md](docs/lambdas.md) when a lambda or helper is refused for a name or construct, or your spec limits what a lambda may write.

## Pitfalls

These cost earlier authors time.

1. **A child construct has every method of its parent** (calling one ends the child) and inherits its `rejected` names. So a child and its parent may not both declare a slot named `fn` (D010).
2. **State needs `record: "calls"` (D015), and exists only at lowering.** Checks never see it.
3. **A slot's `check` runs at the call**, so the instance being built is the last in its list, this call included. Exclude it when you look for duplicates.
4. **A nominal scalar is not a constructor.** A lambda gets one from a parameter, member or intrinsic.
5. **Params need both halves:** the Grammar's `params: { slot }` and the Dialect's `params: { object, name }`, plus a `$` global whose object `environment` fills.
6. **A param value has one form:** `.<slot6>($.<p>)`. `.<slot6>(() => $.<p>)` is B004.
7. **Intrinsics exist only inside lambdas.** `const <NAME> = <intrinsic>(…)` at the top level fails when the file loads.
8. **A name may mean one thing only:** a top-level binding named like a Dialect name, a library entry or a `.fn` is B002.
9. **`state` means two things.** A Dialect's `state` is the run's, what `text(state)` and a UI are handed; a Grammar construct's `state` (`record: "calls"`) is its build-time record. Write each where it belongs.
10. **An Event output has no `from`**: your runtime pushes its records in `step`, and declares how many at most (`events`).

## Not built

Spawning an instance from a lambda, writes outside the handed instance (other than a bump), `emit`, effectful intrinsics, fragments, build-time slots that return grammar, Dialect imports, lambdas or `rest()` in a construct's opening arguments, sampling modes (`lerp`). A view cannot be handed its package's files (a sprite sheet, a font, a photograph) or a Kernel's GLSL (for a shader on the GPU) yet: its snapshot holds state, params, outputs, reads and Grips only, so draw without them. Report a need for one as a gap; don't invent API.
