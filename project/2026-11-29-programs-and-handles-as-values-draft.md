# Programs and handles as argument values: a draft

*2026-11-29, session 16, leaf `hovFva`. A design draft, not built and not ruled. It is stage 2 of [the workbench language plan](2026-11-29-workbench-language-plan.md), answers [the spike's](2026-11-29-workbench-as-a-dialect-spike.md) ruling 8 ("the Definition API hosts a language whose values are Programs"), and takes over the call form of a nested value from [the recursive shape draft](2026-11-29-recursive-shape-draft.md) (its Rulings, 6). The part headed "The draft API" is written to be handed to blind agents before anything is built. Ben's rulings go in the last section. Rulings relied on, each read as standing on this date: the spike's 4 (one file), 5 (a part's name is an identifier), 6 (nesting parked), 7 (`compose()` retires) and 8; the shape draft's 2, 6, 7 and 8. The spike's ruling 3 is superseded by its 8.*

> **Revised from the paper dogfood, 2026-11-29 (session 16).** Six blind legs wrote against this draft ([the findings](2026-11-29-stage2-dogfood-findings.md)). All six took Programs and handles as values. What changes below, by the integrator:
>
> - **Recommendation 10 is overturned: the call form is not built.** Its bar was that the Haiku legs choose calls again; both Haiku legs that nested wrote the literal, and the one leg that wrote calls was a Sonnet. It is parked in [the backlog](backlog.md). Question 7 and "A call for a named shape" stay as the record of the design.
> - **A port in `ctx.programs` is data, not text to parse**: `{ seam, kind: "event" | "value", fields: { <field>: { type, default? } }, note }` (`fields` for a record seam). Four legs parsed `seam` by hand.
> - **`ctx.programs` in a slot's check holds the Programs handed over before that call.** A check that compares across Programs goes in the root's check, which sees them all.
> - **A handle of the wrong kind** (`kind: "event"` given a value input) is B003, naming the kind and the members that fit, as `ref("in", { kind })` is.
> - **B016 keeps its one meaning** (a second root Program opened); a Program opened and never handed over takes the next free B code.
> - **Open, added to the questions for Ben**: 8, how a language whose outputs depend on what it holds declares them (the orbits legs: with holding not composing, a Sequencer "cannot deliver"); 9, `program("<ns>", { dialect })`; 10, how a language publishes what of its record another language's check may read.
> - **Added 2026-11-29 (session 17, leaf `ExXYO7`):** questions 8 and 10 are answered, as a draft not yet ruled, in [the holder outputs draft](2026-11-29-holder-outputs-draft.md). It also takes `record` out of `ctx.programs`.

## The recommendation

1. **Two new argument specs, `program("<ns>")` and `handle("<side>", { of: "<ns>" })`, and nothing else new in a Grammar.** A slot that takes `program("<ns>")` is handed another language's builder chain; it declares that Program's opening name in `<ns>`. A slot that takes `handle(…)` is handed `<part>.out.<port>` (or `.in`, `.frame`, `.param`, `.view`). Both may sit inside a shape, so a tree's leaf can be either.
2. **The kit checks a handle at the call**: that it is a handle, of the side the place takes, of a Program this Program holds, and that the part's Dialect declares the member (B003 with a did-you-mean, B004). Today nothing in kit/define checks any of it (cases 2c and 2d below).
3. **A file's Program is the one its function returns.** Every other Program its code opens must be handed to a `program()` argument; one that never is stays B016. `run` returns the held Programs beside the record.
4. **The holder's record holds a Program as its name and Dialect, not its record.** So a part's edit does not change its holder's content key, and each Program stays lowered and keyed by its own Grammar.
5. **A check reads what a held Program declares through `ctx.programs`**, on the checks a Grammar already has. No new phase.
6. **Holding is not composing.** For a language that is not the workbench language, a held Program is built, checked and readable by checks; nothing steps it. Two Programs run together only when a workbench Program holds both and wires them. This is the recommendation Ben is most likely to overrule: see question 1.
7. **A member of a declared thing: handles dissolve it when the thing is a Program.** For a language with no Programs (a table and its columns), build nothing: a check with `at` does it in a few lines today (case 4b), and the kit already has a namespace computed from the record (`names`, case 4c) that only kit/define's README teaches.
8. **The wrapper's site (W3) goes away with the wrapper.** No `hide this frame` API: it has no client left.
9. **A package's views become known to its builder** when `defineUI` runs, so `<part>.view.<view>` is checked like a port.
10. **The call form is designed here and put in the paper dogfood, and built only if the Haiku legs choose it again.** If it is built, a shape that declares a call is taught as calls only. The case for stopping at the literal is under question 7.

## What the kit does today

`node scripts/stage2-probes/today.js` prints every row ([scripts/stage2-probes](../scripts/stage2-probes/README.md); the kit at commit `aac1c0c`).

| Case | What the kit answered |
|---|---|
| 1a. A builder where a slot takes `data("string")` | `B004 … argument 1: expected a string, got an object` |
| 1b. A builder where a slot takes an object shape whose keys are all optional | **no diagnostics**, and the record holds `{}`: the Program is dropped silently |
| 1c. `data("program")` | `D011 … 'program' is not a shape name.` |
| 1d. Two Programs opened in one `run` | `B016 the Program's code opens a second Program, host 'x', after voice 'lead'` |
| 1e. The same code without `run` | each Program checks alone; the part's own B004 is found only by asking the part |
| 2a. A handle where a slot takes a string | `B004 … expected a string, got an object`, once per handle |
| 2b. What a handle holds | `{ part, dialect, side, name, known, seam }`: everything a check needs is already on it |
| 2c. A handle of a port the Dialect lacks | made silently with `known: false`; the part's `.check()` says nothing |
| 2d. A handle turned into data by hand (`{ part: ref("part"), side, name }`), with a misspelled port, and an input where an output goes | **no diagnostics** for either |
| 2e. The same with the part misspelled | `B003 … there is no part 'laed'. Did you mean 'lead'?` (the kit's own `ref`) |
| 3. What a check is handed | a slot check: `{ slot, args }` and `ctx` of `program, state, error`; the root check: the record and the same `ctx`. Nothing of another Program |
| 4a. `{ table: ref("table"), column: "string" }`, a misspelled column | no diagnostics |
| 4b. The same, checked by hand in the root check with `at` | the author's `G001`, on the line of the call that names the column |
| 4c. `column: ref("column")` with the construct's `names: { column: (record) => […] }` | nothing at `.check()`; at `lower()`, `B003 … there is no column 'totl'. Did you mean 'total'?` at the call |
| 4d. The same namespace, a column of another table | no diagnostics: the namespace is flat |
| 5a. A wrapper in another file makes the builder call | the diagnostic points at `wrapper.js:4`, not at the author's line |
| 5b. The author's own helper in the Program's file makes it | it points at the helper's line |
| 6. `<part>.view` | no keys, and any name is a handle with `known: false`; the part's `.check()` says nothing |
| 7a. A hand-written call whose first argument may be options | `box(box("a"), "b")` gives `{ items: ["b"] }`: the first child is taken as the options and lost |
| 7b. A handle as a leaf of a nested literal | `B004 … fits none of its 2 forms` |

Case 2c is the "nothing checks the port" the Haiku documentation check reported. It is exact: the only judge of `known` is kit/compose's S111, at `.wire`, so a language that takes a handle any other way gets no check at all. Case 1b is a small bug on its own (an object shape accepts a builder).

For a nested value written as calls of plain helpers, [the shape draft's](2026-11-29-recursive-shape-draft.md) cases 3a to 3d still stand (`node scripts/shape-probes/today.js`): it builds, write-back is H011, and a misfit points at the builder call, not the helper call.

## The two clients

*For Ben, not for the blind legs: these use real names, and the dogfood's tasks will be close to them.* Package names and ports are the sketch's, invented where the sketch is silent.

**(a) The workbench language.** `program` serves it as a part, `handle` as a wire's ends, an edge's frames and a page's views.

```js
// workbench.grammar.js, in part
shapes: {
  cell:  oneOf("split", "tabs", "stack", handle("view", { of: "part" }), enumOf([...GENERATED_VIEWS])),
  split: { dir: enumOf(["row", "column"]), items: listOf({ share: data("number", { above: 0 }), cell: "cell" }, { min: 2 }) },
  tabs:  { tabs: listOf("cell", { min: 1 }) },
  stack: { stack: listOf(handle("view", { of: "part" }), { min: 2 }) },
},
constructs: { workbench: { opens: [name()], slots: {
  part: { kind: "decl", args: [program("part")] },
  edge: { kind: "decl", args: [handle("frame", { of: "part" }), handle("frame", { of: "part" }), data(edge)] },
  wire: { kind: "decl", args: [handle("out", { of: "part" }), handle(["in", "param"], { of: "part" }), opt(data(wireOptions))] },
  show: { kind: "decl", args: [data("cell")], once: true, required: true },
},
  check(record, ctx) { /* kit/compose's analysis, reading each part's seams, record and package from ctx.programs */ } } },
```

```js
import { workbench } from "workbench";
import { fm } from "fm";
import { mixer } from "mixer";

export default ($) => {
  const lead = fm("lead").operator("carrier", { ratio: 1 });
  const mix = mixer("mix").channel("a");
  return workbench("studio")
    .part(lead).part(mix)
    .wire(lead.out.audio, mix.in.a)
    .show({ dir: "row", items: [
      { share: 2, cell: lead.view.face },
      { share: 1, cell: { tabs: [mix.view.meters, "controls"] } },
    ] });
};
```

**(b) The Sequencer importing the synth** ([the sketches](2026-11-27-workbench-sketches.md), Combination Workbench 2). `program` serves it as a voice, `handle` as what a trigger plays, and `ctx.programs` as the check that a trigger's record fits the voice's input.

```js
// sequencer.grammar.js, in part
constructs: { sequencer: { opens: [name()], slots: {
  voice:   { kind: "decl", args: [program("voice")] },
  shape:   { kind: "decl", args: [name("shape"), data({ kind: enumOf(["circle", "path"]), r: "number" })] },
  trigger: { kind: "decl", args: [ref("shape"), handle("in", { of: "voice", kind: "event" }), data(recordOf("number"))],
    check(call, ctx) {
      const [, to, fields] = call.args;                       // to: { part, side, name }
      const input = ctx.programs[to.part].in[to.name];        // { seam: "Event<{ pitch: f64, … }>", note }
      /* each key of `fields` is a field of that seam: else the author's own code, with { arg: 2 } */
    } },
} } },
```

```js
import { sequencer } from "sequencer";
import { fm } from "fm";

export default ($) => {
  const lead = fm("lead").operator("carrier", { ratio: 1 });
  return sequencer("orbits")
    .voice(lead)
    .shape("ring", { kind: "circle", r: 80 })
    .trigger("ring", lead.in.note, { pitch: 60 });
};
```

This file builds and checks alone. To hear it, a workbench Program holds `lead` and the sequencer as two parts and wires the sequencer's output to `lead.in.note` (recommendation 6). **Page Layout importing a font** is the second non-workbench use and the one for a tree's leaf: `.face(body)` takes `program("face")`, and a box in the document tree names it, `{ text: "…", face: body }`, through `ref("face")`.

## The draft API

*This section is what a blind agent is given, with `kit/START.md` and `kit/API.md`. Words in angle brackets are yours to choose, as in those pages. It adds to those pages: `program` and `handle` are imported from `"kit/define"` beside `name`, `ref` and `data`.*

> **Revised in place, 2026-11-29 (session 18), by the integrator**, so that this section and [the holder outputs draft's](2026-11-29-holder-outputs-draft.md) section of the same name read as one API with no patch between them. Nothing here is a new decision: each change is from the revision block at the top of this draft, from the Rulings below, or from the holder outputs draft's Rulings. Every changed line carries *(revised)*. What changed: the `dialect` option; a handle of the wrong kind; `ctx.programs` (no `record`, a port as data, strict reads, what a slot's check sees); a Program handed to two holders; the code for a Program never handed over; and the call form, which is parked and no longer part of the API.

### A Program as an argument

A language may take another language's Program as an argument:

```js
<slot1>: { kind: "decl", args: [program("<ns>")] },                       // .<slot1>(<part>)
<slot2>: { kind: "decl", args: [program("<ns>"), data({ <…> })] },        // .<slot2>(<part>, { <…> })
<slot5>: { kind: "decl", args: [program("<ns>", { dialect: "<Dialect name>" })] },   // only a Program of that language (revised)
```

- **The value is a builder chain**: what another package's builder returned, `<builder2>("<part>").<…>`, held in a `const` or written in place. Anything else is B004.
- **It declares the Program's opening name in `<ns>`**, as `name("<ns>")` would: unique (B002), and a JavaScript identifier (B004).
- **`program("<ns>", { dialect: "<Dialect name>" })` takes only a Program of that Dialect**; any other is B004, naming both. Without the option the slot takes a Program of any language. *(revised: the first draft had "refuse the wrong kind in a check")*
- **The record** keys the slot by the Program's name, as after `name()`. The Program's own entry is `{ dialect: "<its Dialect's name>" }`: the value under its name when `program()` is the slot's only spec, else the first item of the list of that call's arguments. The Program's record is not in yours.
- **The kit builds and checks the Program with its own Grammar**, once, and reports its diagnostics with yours, each at its own line. If it does not build, yours is not built, and nothing that names it is judged.
- **A Program may be handed to more than one Program of a file** (a language that holds it, and the workbench Program that runs them together). It is one Program: built and checked once. *(revised: it was said only in prose)*
- **A Program is always named by its value**, never by text. Inside a shape, `ref("<ns>")` of a namespace that `program()` declares takes the Program: `{ <key>: <part> }`. Its record form is the name. `"<part>"` there is B004, with the fix.

### A handle as an argument

Every builder has `.out.<port>`, `.in.<port>`, `.frame.<frame>`, `.param.<param>` and `.view.<view>` (API.md ▸ Seams, "Handles"). A slot may take one:

```js
<slot3>: { kind: "decl", args: [handle("out", { of: "<ns>" }), handle(["in", "param"], { of: "<ns>" }), opt(data({ <…> }))] },
<slot4>: { kind: "decl", args: [data({ <key>: handle("in", { of: "<ns>", kind: "event" }), <field>: "number" })] },
```

- **`handle(<side>, { of: "<ns>" })`**: `<side>` is one of `"out" "in" "frame" "param" "view"`, or a list of them. `of` is required: the namespace a `program()` of yours declares. `kind: "event"` or `"value"` narrows an `out` or `in` (as `ref("in", { kind })` does).
- **The kit checks it at the call.** Not a handle: B004 (text such as `"<part>.out.<port>"` gets the fix to write the handle). A side the place does not take: B004, naming both. A Program this one does not hold in `<ns>`: B003, resolved forward. A member the part's Dialect does not declare: B003, with a did-you-mean and the members it has. A member of the wrong kind (`kind: "event"` given a value input): B003, naming the kind and the members that fit, as `ref("in", { kind })` does. *(revised)*
- **The record form** is `{ part: "<part>", side: "<side>", name: "<member>" }`.
- **A handle is still not a value.** Reading it, comparing it or doing arithmetic on it in the Program's code is refused, as it is today.
- **A handle may sit inside any shape**, as `ref` and `lambda` may.

### Reading a held Program in a check

Every check of your Grammar (a slot's, a construct's, the root's) has `ctx.programs`:

```js
check(call, ctx) {
  const <h> = call.args[<i>];                                // a handle's record form
  const <decl> = ctx.programs[<h>.part][<h>.side][<h>.name]; // what the part's Dialect declares there
  if (<…>) ctx.error("<code>", "<message>", { arg: <i> });
}
```

- **`ctx.programs.<part>`** is `{ name, dialect: "<Dialect name>", out, in, frame, param, view }`. Each side is an object by member name: a port is data, `{ seam: "<seam as text>", kind: "event" | "value", fields: { <field>: { type, default?, options? } }, note }` (`fields` for a record seam; `options` when a field's type is an enum), a frame `{ dims }`, a param its declaration, a view `{ label, frame }`. *(revised: a port was text to parse)*
- **There is no `record`.** A check reads what the held Program's language offers: its ports as data, and the values of its `declared` outputs (the holder outputs draft's section, "An output known when the Program is built"). *(revised)*
- **A name that is not there is refused, never `undefined`**: a part, a member of a side, a member of a family. The check stops with a diagnostic at your Grammar that lists the names there are. Do not guard a read with `?.` or `??`. *(revised)*
- **A slot's check sees the Programs handed over before that call**; the construct's and the root's check see them all, whatever their order in the file. A check that compares across Programs goes there. *(revised: the first draft gave every check all of them)*
- A check runs only when every Program it may read built.
- **Checks only.** `environment`, a convention and a runtime do not get it: what your language means at run time is in your own record.

### A file with several Programs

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

- **The file's Program is the one the function returns.** Every other Program the code opens must be handed to a `program()` argument of a Program of this file. One that is opened and never handed over is refused with a B code of its own, naming it and the slots of this file's Programs that take a Program. B016 keeps its one meaning: a second root Program, where the Grammar of the first takes none. *(revised: both were B016)*
- **`$` is the returned Program's params.** A lambda reads its own Program's `$`, as before. Build-time code may not read a held Program's param: set what the held Program needs with a literal.
- The file's top-level `const`s and helpers are visible to every Program's lambdas.
- **Holding is not running.** A Program your Program holds is built and checked; your runtime is not handed it and nothing steps it. Programs run together when a workbench Program holds them all and wires them. What a language that holds Programs may send them, and what it may read of them, is the holder outputs draft's section.

### A member of something your own Program declares

A member of a held Program is a handle. A member of a thing your own Program declares (a `<column>` of a `<table>`) has no helper: take `{ <thing>: ref("<ns>"), <member>: "string" }` and check the member in the construct's `check`, placing the error with `at` (API.md ▸ Slot options).

### A call for a named shape

> **Parked, and not part of the API** (the Rulings below; [the backlog](backlog.md)). Kept as the record of the design. `scripts/holder-dogfood/cut.sh` stops before this heading.

A named shape that is an object may be given a call, so a nested value can be written as nested calls:

```js
shapes: {
  <row>:  data({ <rowKey>: listOf("<cell>"), "<field>?": "number" }, { call: ["...<rowKey>"] }),
  <box>:  data({ <field>: "number", "<style>?": ref("<ns>"), "<inside>?": listOf("<box>") }, { call: ["<field>", "...<inside>"] }),
  <leaf>: data({ <key>: handle("view", { of: "<ns2>" }), "<field>?": "number" }, { call: ["<key>"] }),
},
```

```js
export const { <row>, <box>, <leaf> } = <builder>.shapes;      // in the Grammar file, beside the builder
```

- **`call` lists the shape's keys in the order the call takes them.** A key written `"...<key>"` is last, is a `listOf`, and takes the rest of the arguments as its items.
- **Every other key is given in one plain object, first:** `<box>({ <style>: "<name1>" }, <n>, <box>(<n>))`. Leave the object out when you set none of them.
- **A plain object written in a call is always its options, and only the first argument may be one.** A child is a call, a name, a handle or a Program, never an object literal. The kit knows a value a call returned from an object you wrote, so a first child is never mistaken for options.
- **A call is the literal.** `<box>(<n>, <box>(<n>))` is exactly `{ <field>: <n>, <inside>: [{ <field>: <n> }] }`: the same record, the same address, the same checks, the same depth. A literal may hold calls; a call may not hold a literal node.
- **The page edits a number, string or boolean written in a call in place**, as it does in a literal. A node held in a `const`, or a call imported under another name, cannot be edited from the page (H011).
- **A diagnostic about a node points at that node's call**, not at the builder call that holds the tree.

The document of boxes of the shape draft, as calls:

```js
export default ($) => <builder>("<name>")
  .<slot1>("<name1>", { <…> })
  .<slot2>(<box>(<n>,
    <box>({ <style>: "<name1>" }, <n>),
    <box>(<n>,
      <box>(<n>),
      <box>({ <style>: "<name1>" }, <n>))));
```

### What to report

Where you took a Program or a handle, and where you fell back to a name as text, and why. Whether you wrote a nested value as a literal or as calls, and why. Each rule above that made you guess. What a check of yours needed from a held Program and could not read. What you wanted to write and could not.

## The questions, with the options passed over

### 1. A Program as an argument value, and several Programs in one file

| Option | Verdict |
|---|---|
| **A. `program("<ns>")`: the value declares its own name** | **Recommended.** One argument, one name: the spike's `G304` (two names that must agree) cannot happen. It is the spike's W1 done by the kit |
| B. A shape name, `data("program")`, with a separate `name()` beside it | Passed over: `.part("<part>", <part>)` says the name twice |
| C. Programs in files of their own, resolved by the loader | Retired by ruling 4 (one file) |
| D. A requirement in the spec, `program("<ns>", { in: { <port>: "<seam>" } })` | Passed over for now: a check with `ctx.programs` says it, and a second way to compare seams is surface. Page Layout ("this Program is a font") is the client that would bring it back |

**What the kit keeps of a held Program.** Its diagnostics, reported once by the file's `run` with its own sites (the file is the same, so lines are right; B messages already name their Program, as case 1e shows). Its record, sites and handles are its own and unchanged: `siteOf(<its record>, …)` works as today. `run` returns `{ record, diagnostics, programs: { <name>: { dialect, record } } }`, so the build result of a file exists whole when no run does, which is what [the host inventory's](2026-11-29-host-inventory.md) "nothing outlives a run" asks a core to hold.

**What the record holds.** The name and the Dialect's name. Passed over: the held Program's record nested in the holder's. A part's revision bumps when its content key changes, so a nested record would restart the Sequencer whenever a voice's literal changed, and `lower(record)` would have to lower two languages.

**Several Programs in one file (W4).** The returned Program is the file's. Passed over: letting any number open freely (hidden trial r22p's stray `spare` Program would build silently again), and a function per part (`.part(($) => …)`), which no blind designer wrote.

**`$`.** Recommended: the returned Program's params only, and a build-time read of a held Program's param is refused with a code of its own (the next free B code). This is today's glue (`S104`) narrowed, not widened: a language that holds a Program keeps its own `$`, which the Sequencer needs. Passed over: one `$` answering any Program's params by name (issue `aRnKm8`'s question: two voices both declare `cutoff`), and `$.<part>.<param>` (a part named like a param). Either can be added later without changing a record.

**What holding means at run** is question 1 for Ben.

### 2. A handle as an argument value

| Option | Verdict |
|---|---|
| **A. `handle(<side>, { of })`, checked by the kit at the call** | **Recommended.** The handle already carries its part, Dialect, side, name, `known` and seam (case 2b); the spec only has to look. Serves the workbench's wires and the Sequencer's triggers alike |
| B. The spike's W2: a wrapper turns the handle into `{ part: ref("part"), side, name }` | What an author can do today. Nothing checks the side or the member (case 2d) |
| C. Text, `"<part>.out.<port>"` | Passed over: all three blind kit legs wrote references as text, each resolved by check code written by hand ([the probe's findings](2026-11-29-workbench-design-probe-findings.md), "References") |

The codes are the ones `ref` and `data` have (B003, B004), so kit/compose's S111 (no such port) and S102 (a part not in the composition) can retire into them at stage 3. `of` is required so that one rule holds: a Program must be held to be named. Passed over: the record form as text (a check would parse it), and a `seam` option on the spec (comparing seams is kit/compose's analysis, reached through question 3).

Not settled here, for stage 3: the workbench's `page.out.<control>`, a part no Program declares (the spike's W5). It needs either a Program a language holds without declaring, or a second form in a `oneOf`. No other client has asked for it.

### 3. A check that reads the parts' declarations

| Option | Verdict |
|---|---|
| **A. `ctx.programs` on the checks a Grammar already has** | **Recommended.** kit/compose's analysis becomes the workbench Grammar's root check, placing each diagnostic with `at`; the Sequencer's trigger check is the few lines client (b) shows |
| B. A new phase, `elaborate(record, programs)` | Passed over: a second place for checks, with its own rules for sites |
| C. Leave it in kit/compose behind a hand-written elaboration (the spike) | What stage 3 exists to retire |

What a package's loader knows and its Dialect does not (the UI's Controls, the runtime's clock and event maxes, the version) reaches `ctx.programs.<part>` only when the host passes the loaded packages in `BuildOptions`, as kit/compose's `options.packages` and `options.runtimes` work today. A check that needs one and lacks it says so, as S111's fix does.

One gap this opens: a check that compares a literal with a seam (the Sequencer's) needs kit/seam's judge, and a package may import only `"kit/define"`. One function re-exported there; named for the build leaf, not designed here.

### 4. A reference to a member of a declared thing

**Handles dissolve it for Programs.** The two kit legs that asked wanted "a knob of the package of program lead": that is `<part>.param.<param>`.

For a language with no Programs:

| Option | Verdict |
|---|---|
| **A. Nothing new: a check with `at`, or `names`** | **Recommended.** Case 4b is a four-line loop in the root check (`scripts/stage2-probes/grammars.js`), and `didYouMean` is exported for the suggestion. `names: { <ns>: (record) => […] }` on a construct without state is a namespace computed from the record and gives B003 and a did-you-mean (case 4c). It is taught only in `kit/define/README.md`, which an agent building a language is told not to read: teach it in `kit/docs/names.md` |
| B. A scoped `names`: `{ <thing>: ref("<ns1>"), <member>: ref("<ns2>", { of: "<thing>" }) }`, the function handed the thing's name | Passed over until asked for. It closes case 4d (another table's column) and is the smallest addition that would. No leg has needed it without Programs |
| C. A qualified ref into a `name(ns, { within })` namespace from outside | Passed over: serves only members declared by a child construct |
| D. `name()` inside a shape | Already decided against: a nested value declares no name |

What would bring B back: a non-workbench leg that writes the member check by hand and calls it a gap, as the tree checks were called.

### 5. A call's site when a surface wraps the builder (W3)

**It goes away for the kit:** `program` and `handle` are taken by the generated builder, so no wrapper stands between the author and it. The generated calls of question 7 live in kit/define, whose frames `site.js` already skips. It remains for a package author who wraps a generated builder in a file of their own (case 5a), and nobody does: the pages tell an author to report a gap, not to wrap.

Passed over: `hideFrom(import.meta.url)`, a list of files `site.js` skips. It is small (my estimate: about ten lines, not written) and would work in every engine, since it compares frame URLs as `site.js` already does, unlike the spike's V8-only `stack.js`. If Ben agrees it goes in the backlog, un-parked by a package that ships a wrapper. Case 5b (the author's own helper) is correct as it is: that line is where the call is.

### 6. A package's views

The leaf says views "have no handle today". They have one since the view prototype, `<part>.view.<view>`, and it is always `known: false` (case 6): a builder does not hold its package's UI, so only kit/compose can judge it, and only when the host passes the packages.

| Option | Verdict |
|---|---|
| **A. `defineUI(<builder>, …)` tells the builder's Grammar the views it declares** | **Recommended.** The call already takes the builder. A view handle is then `known` like a port, carries `label` and `frame`, and `handle("view")` checks it. With no UI defined for that Grammar when the check runs, the B003 says so and names `defineUI` |
| B. Views move into the Dialect, beside `ports` | Passed over: it reopens the view contract a day after it was ruled |
| C. As today: judged only with the host's packages | Passed over: a Grammar that takes a view would be unchecked in every test that loads no package |

Generated views (`editor`, `controls`, …) stay words of the workbench language, an `enumOf`: they are the page's, not a part's. Stage 5 makes a tool a package, and then they are handles too. The client that is not a workbench: the book every workbench carries, placing a part's view in a page of text. It is not one of the sketches' combinations.

### 7. The call form of a nested value

| Question | Recommended | Passed over |
|---|---|---|
| How a shape declares its call | `data({ … }, { call: ["<key1>", "...<key2>"] })` on a `shapes` entry: positions to keys, one rest key last. A malformed list is D011 | A separate `calls:` table (the keys would be said in two places); a call for every named shape whether asked or not |
| Options or children | **A branded value.** A generated call returns a plain frozen object the kit remembers. A plain object the kit does not remember, as the first argument, is the options; anywhere else it is B004 with the fix to write the call. This is `h(tag, props, …children)`, an idiom every model knows | Options last (lost behind a long list of children, and the same ambiguity without the brand); every key positional (a key before the rest key cannot be skipped); options as chained methods, `<row>(…).<field>(<n>)` (no braces at all, but a second kind of builder beside the Program's, with its own rules for where a chain ends) |
| A leaf that is a handle or a Program | The expression itself, in either spelling: `<part>.view.<view>`, `<part>`. Its record form is question 2's. A leaf that needs a key of its own is a shape with a one-key call, `<leaf>(<part>.view.<view>)` | A call the kit makes per handle side |
| Write-back inside a call | `kit/page/writeback.js` walks a call by the same table: a positional key is an argument, a rest key's item `[<i>]` is an argument further on, any other key is a property of the first argument's object. The address does not change. A key the text does not write, a node in a `const`, or a call under another import name is H011 | Leaving H011 for every call: a tree written as calls could then not be dragged, and layout shares are the first thing a page drags |
| Where the calls are exported from | `<builder>.shapes`, destructured and exported by the Grammar file | Methods on the builder itself (`<builder>.<row>` collides with `.lower`, `.dialect`, `.grammar`); a second module |
| A diagnostic's site | The node's own call: the kit sees each node made, so it keeps a site per node. A literal keeps the builder call's site and the path | One site for the whole tree, as today's helpers have |

**The case for not building it.** It is a second spelling of every tree, by construction: the same record, so nothing can be said with it that the literal cannot say. Every page, reference and snippet that shows a tree then shows two, and readers meet Programs that mix them. Its evidence is one Haiku leg against two Sonnet legs. Its cost is real: generated functions, the brand, a table per shape, and a new walk in write-back, the module where a wrong edit corrupts a person's text. The brace-balancing it helps with fails loudly today (a syntax error with a line), and one node per line helps too. And an author who wants calls can write three helper functions today, losing only write-back and per-node sites (the shape draft's cases 3a to 3d).

**The case for it.** A site per node is the one thing the literal cannot give: with a literal, every error in a forty-line page points at line 3. A tree whose leaves are handles and Programs is already not a literal a person could type into a form. And the three js-arm designers of the probe, free to write any JavaScript, all wrote calls. It serves Page Layout's document of boxes as it serves a page of rows and columns.

**Recommended.** Put this design in the stage 2 paper dogfood beside the literal. Build it only if the Haiku legs choose calls again, and then teach a shape that declares a call as calls only, so the pages show one spelling per shape and the literal remains what the record is.

## Seams for the build leaf

- `kit/define/index.js`, `validate-grammar.js`: the two specs (their options are D011 when malformed; `of` naming no `program()` namespace is D011 with a did-you-mean); both allowed inside shapes; `ref` into a `program()` namespace.
- `kit/define/record.js`, `shapes.js`: matching a builder and a handle, their record forms, and the B003 for an unknown member (`handles.js` has `known` and the declared names).
- `kit/define/grammar.js`: a Program keeps the Programs it was handed; `.check()` and `.build()` check each once; `ctx.programs`. Case 1b's silent `{}` is fixed on the way (an object shape refuses a builder and a handle).
- `kit/define/params.js`: `run` with several openings, B016 judged when the code returns, B017 unchanged, the refusal of a held Program's param, and `programs` in the result. An error the file's own code throws (a misspelled part is a ReferenceError: the spike's W10) is placed at its first frame in the file.
- `kit/define/ui.js`, `handles.js`: views registered on the Grammar; the view side's `known`.
- `kit/define/sites.js`: an override's address when a file holds several Programs. kit/compose's `callGlue` takes one flat `args` today.
- `kit/compose/glue.js`: the S301 scan (a handle tested as a condition) belongs to any file that holds handles; it moves to kit/define with the trap that `handles.js` already has.
- For the call form only: `kit/define/shapes.js` (the generated functions and the brand), `site.js` (a site per node), `kit/page/writeback.js` (the walk).
- `kit/API.md`, `kit/docs/names.md`, `kit/docs/record.md`, `kit/glossary.md` (a Handle is "not a value" there; it becomes an argument value that is still not a JavaScript value).

## What I did not verify

- Nothing in "The draft API" has been built or given to an agent.
- That `defineUI` can register its views on the builder's Grammar before every check that needs them: read from `kit/API.md` (the call takes the builder), not run. Two `defineUI` calls on one builder is not thought through.
- That `ctx.programs.<part>.out.<port>` can be filled from the Dialect value: `dialect.seams` exists (`kit/define/dialect.js`, read) and case 2b shows the seam text on a handle; the object's exact shape here is a proposal.
- How `callGlue`'s flat `args` tells two parts' calls apart when their instances share a name: read in `kit/compose/glue-load.js`'s comment, not probed.
- That write-back keeps working on the literal leaves beside a handle leaf: the shape draft read it and did not run it; nor did I.
- The brand surviving what authors do to a node (a spread copy loses it and is then refused as a literal child): reasoned, not prototyped.
- kit/compose's analysis as a root check: `analyze.js` was not read. That every S diagnostic can be placed with `at` is an assumption; the spike placed them from sites it rebuilt by hand (W6).
- Client (b)'s package names and ports are invented where the sketch is silent. Client (a)'s page is written as a tree, which leaf `mfCMDO` has not ruled.
- Case 1b's cause (why an object shape accepts a builder) was not looked for.

## Questions for Ben

1. **Is holding composing?** I recommend no: a held Program is built, checked and readable by checks, and only a workbench Program runs Programs together. Then the Sequencer "importing" the synth means its triggers name the voice's inputs, checked, and a workbench Program still wires the two. You would pick the other way (a holder's handle arguments become wires, and a Sequencer file plays its voice alone) if "imports the FM synth to provide sounds" must be true of one Sequencer file. That is nesting by flattening, which ruling 6 parked, and a second way to wire, which this leaf was told not to plan.
2. **`$` in a file of several Programs: the returned Program's only?** I recommend yes, with a held Program's param refused at build time, as a glue refuses all of them today.
3. **The record holds a held Program's name and Dialect, not its record.** I recommend this. You would nest the record if a holder's runtime should read a held Program's declarations with no wire (Page Layout reading a font's x-height).
4. **A member of a declared thing without Programs: build nothing, and teach `names`?** I recommend yes. Option B of question 4 is small if you would rather the dogfood have it.
5. **Views known through `defineUI`?** I recommend yes.
6. **The call form: in the paper dogfood, built only on a repeat of the Haiku result, and then taught as the one spelling of a shape that declares a call?** I recommend this. You would stop at the literal now if any second spelling is too much; the design above is then a record of why.
7. **The paper dogfood's legs.** I recommend two Sonnet and two Haiku legs, given "The draft API" with the kit's pages: the workbench language, and the Sequencer or Page Layout, each on both models.

## Rulings

**Ben, 2026-11-29, session 17.** The integrator put the questions to him with the draft's recommendations.

- **Question 1: holding is not composing.** Shown both versions on the Sequencer file (A: a held Program is built, checked and readable, and a workbench Program wires the two; B: the holder's handle arguments become wires and the file plays alone), Ben: "B sounds like it's trying to do something magic/automatic, but the pitfall is that unless we give the user control, you're stuck with the automatic behavior. A sounds like the right call for now." Recommendation 6 stands. What it leaves to design before the build: questions 8 and 10.
- **The call form stays parked** (question 6): "Yes, park it".
- **Questions 2, 3, 4 and 5, and `program("<ns>", { dialect })`**, were put to him as one item with a yes recommended on each (`$` answers the returned Program's params only; the holder's record keeps a held Program's name and Dialect, not its record; nothing new for a member of a declared thing without Programs, and the docs teach `names`; views known through `defineUI`; the `dialect` option is added). Ben: "Those sound like good calls." Questions 2 and 3 are stated for holding as the draft has it, and are read again if question 1 goes the other way.
- **Still open**: question 8 (how a language whose outputs depend on what it holds declares them) and question 10 (how a language publishes what of its record another language's check may read); both wait on question 1.

**The integrator, 2026-11-29, session 16**, from the paper dogfood, each open to Ben's overruling: the call form is not built and is parked (question 6 answered by the draft's own bar); the four changes in the revision block at the top are taken into the design.
