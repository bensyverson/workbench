# A draft addition to the kit

None of this is built. Words in angle brackets are yours to choose, as in the kit's pages. Part 1 lets an argument be a nested value. Part 2 lets an argument be another language's Program, or a handle of one. Part 3 lets a language's ports follow its Program, and lets a language say what of its Program another language's check may read. `program` and `handle` are imported from `"kit/define"` beside `name`, `ref` and `data`.

Part 3 adds to part 2. Where they differ, part 3 wins.

# Part 1: shapes that hold themselves



### Shapes with a name

A Grammar may name a shape, and a named shape may hold itself:

```js
export const <builder> = defineGrammar(<dialect>, {
  root: "<root>",
  shapes: {                                      // each key is a shape name, written wherever "number" may be
    <node>: <shape>,                             // any shape; inside it, "<node>" is this shape again
    <node2>: data(<shape>, { depth: <max> }),    // optional: a <node2> nests at most <max> deep (from your spec)
  },
  constructs: { <root>: { opens: [name()], slots: {
    <slot>: { kind: "decl", args: [data("<node>")], once: true },
  } } },
});
```

- **A shape name is an identifier of yours**, declared once in `shapes`. It may not be one of the kit's (`number string boolean string[] number[]`). Name it in any shape, in `shapes` or in a slot's `args`: `data("<node>")`, `listOf("<node>")`, `recordOf("<node>")`, `oneOf("<node>", "string")`, `{ <key>: "<node>" }`. A name that is not declared is D011, with a did-you-mean.
- **A shape must be able to stop** (D036). It may hold itself only under an object key, a `listOf` or a `recordOf`, and some value of it must hold no further value of it: an optional key (`"<key>?"`), a list (which may be empty), or a `oneOf` branch that does not hold it. `{ <key>: "<node>" }` inside `<node>` never ends, and `oneOf("<node>", "string")` as `<node>` itself goes nowhere.
- **A shape object may not hold itself in JavaScript** (`const s = {}; s.<key> = listOf(s)` is D036). Name it instead.
- **Depth.** A `<node>` directly in the argument is 1 deep; a `<node>` inside it is 2. A value deeper than the shape's `depth` is B004 at the call, naming the place and the bound. The kit refuses any value past 64 levels of named shapes, declared or not.
- **A nested value declares nothing.** `name()` inside a shape is refused, as it is today (D011). A `ref("<ns>")` inside a nested value names a `<ns>` the Program declares with a slot, earlier or later, exactly as a `ref()` at the top of an argument does (B003, with a did-you-mean).
- **The record** holds the value as written, nested as written: your keys, an omitted `"<key>?"` absent, a lambda as its source text, a ref as the name. The kit adds no key and no id. If your code must tell two kinds of node apart, give each a key the other lacks, or a key that is an `enumOf` of one value.
- **An address** reaches any place in a nested value by its path, as it does in any argument: `arg.<tag>.<slot>:0.<key>[<i>].<key>[<i>].<field>`. The page writes a number, string or boolean back into the literal there. So write the tree as a literal at the call: a part of it held in a `const` or returned by a helper of your own still builds, and cannot be edited from the page (H011).

### A document of boxes

One shape that holds a list of itself. A box with no `<inside>` is a leaf.

```js
shapes: {
  <box>: { <field>: data("number", { min: <min> }), "<style>?": ref("<ns>"), "<inside>?": listOf("<box>") },
},
constructs: { <root>: { opens: [name()], slots: {
  <slot1>: { kind: "decl", args: [name("<ns>"), data({ <…> })] },       // what a box's <style> names
  <slot2>: { kind: "decl", args: [data("<box>")], once: true },
} } },
```

```js
export default ($) => <builder>("<name>")
  .<slot1>("<name1>", { <…> })
  .<slot2>({ <field>: <n>, <inside>: [
    { <field>: <n>, <style>: "<name1>" },
    { <field>: <n>, <inside>: [
      { <field>: <n> },
      { <field>: <n>, <style>: "<name1>" },
    ] },
  ] });
```

The record's `<slot2>` is that object. The last box's `<field>` is at `arg.<name>.<slot2>:0.<inside>[1].<inside>[1].<field>`.

### A page of rows and columns

Two shapes that hold each other, and a leaf that is the name of something a slot declares. Each kind of node has one key of its own, so a reader (and your code) tells them apart by that key.

```js
shapes: {
  <cell>: oneOf("<row>", "<column>", ref("<ns>")),
  <row>: { <rowKey>: listOf("<cell>"), "<field>?": "number" },
  <column>: { <columnKey>: listOf("<cell>"), "<field>?": "number" },
},
constructs: { <root>: { opens: [name()], slots: {
  <slot1>: { kind: "decl", args: [name("<ns>"), data({ <…> })] },       // the things a page places
  <slot2>: { kind: "decl", args: [data("<cell>")], once: true },
} } },
```

```js
export default ($) => <builder>("<name>")
  .<slot1>("<name1>", { <…> })
  .<slot1>("<name2>", { <…> })
  .<slot1>("<name3>", { <…> })
  .<slot2>({ <columnKey>: [
    { <rowKey>: ["<name1>", { <columnKey>: ["<name2>", "<name3>"] }], <field>: <n> },
    "<name1>",
  ] });
```

# Part 2: Programs and handles as arguments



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

# Part 3: ports that follow the Program, and what a held Program publishes



> **Corrected in place, 2026-11-29 (session 18), by the integrator, to Ben's ruling 5 below**: a `to` member that no line covers is a warning. The three lines that said "refused" or "error" for that case now say warning and carry *(ruled: a warning)*. The stage 2 section was revised the same day and no longer has `record` or a port as text, so the two sections agree.

### A port per declared name

A port may have **members**: one port for each name your Program declares in a namespace of your Grammar.

```js
ports: {
  out: { <port1>: { each: "<ns>", seam: "Event<{ <…> }>", note: "<what one record means>" } },
  in:  { <port2>: { each: "<ns>", seam: "<seam>", required: true, note: "<what it controls>" } },   // or default: <v>
},
```

- **`each: "<ns>"`** names a namespace a `name("<ns>")` or a `program("<ns>")` of your Grammar declares. A Program that declares `<name1>` and `<name2>` there has the ports `<port1>.<name1>` and `<port1>.<name2>`. A Program that declares none has none.
- **Every member has the port's `seam`, `note`, and `default` or `required`.** Write them once.
- **A member's handle** is `<part>.out.<port1>.<name1>` (or `.in.`). It exists once the Program has declared the name. Its record form is `{ part: "<part>", side: "<side>", name: "<port1>", member: "<name1>" }`.
- **A family is not a port.** `<part>.out.<port1>` with no member is refused where a port is taken (B004, naming the members). A `handle(<side>, { of: "<ns>" })` argument takes a member. `handle(<side>, { of: "<ns>", family: true })` takes the family and nothing else.
- In v0 a family is an Event output, an Event input or a value input. A value output with members is not built: report a need for one.

### An output per input your Program names

A language that holds Programs and names their inputs with handles (the stage 2 section, "A handle as an argument") may send to each input it names:

```js
ports: { out: { <port3>: { to: "<ns>", note: "<what is sent>" } } },
```

- **`to: "<ns>"`** names a `program("<ns>")` namespace of your Grammar. Your Program gets one Event output for each distinct input, of a Program held in `<ns>`, that it names with a handle anywhere in its arguments. The member's name is `<part>.<input>`.
- **It is for Event inputs.** *(revised)* Every `handle("in", { of: "<ns>" })` place of a `to` namespace takes `kind: "event"` (D031 if one does not). To set a value input of a held Program from yours is not built: report a need for it.
- **A member's seam is the seam of the input it names.** You write no `seam`. *(revised)* Check what your Program's author wrote against `ctx.programs.<part>.in.<input>.fields` (below): every key is a field, and every field with no `default` is given. Your runtime pushes what they wrote. The kit fills a field they left out from that input's `default`, as a wire does for any producer that lacks a field (API.md ▸ Seams); your runtime cannot read another Program's defaults and need not.
- **Its handle** is `<part2>.out.<port3>.<part>.<input>`, where `<part2>` is your Program. Its record form has `member: "<part>.<input>"`.
- **Naming an input sends nothing.** Your language declares an output and your runtime pushes into it. A record reaches the input only when a workbench Program wires the member (next).
- Two calls that name one input share one member. A Program that names no input has no member.

### What a workbench Program writes

A member is wired like any port:

```js
return <workbench>("<name>")
  .part(<part>).part(<part2>).part(<part3>)
  .wire(<part2>.out.<port3>.<part>.<input>, <part>.in.<input>)                 // a member of a `to` family, to the input it names
  .wire(<part2>.out.<port3>.<part>.<input>, <part3>.in.<input2>, { <…> })      // or to any other input: yours to choose
  .wire(<part3>.out.<port>, <part2>.in.<port2>.<name1>);                       // into a member of an input family
```

One call stands for the wires of a whole `to` family:

```js
  .wireEach(<part2>.out.<port3>)                // or .wireEach(<part2>.out.<port3>, { <wire options> })
```

- **`.wireEach(<family>)` is exactly these wires**: for each member of the family that no `.wire` of this Program starts from *(revised)* and no `.leave` names, `.wire(<member>, <the input it names>, { <wire options> })`. The plan prints each. Nothing else is implied by it, and nothing is wired without it.
- **To treat one member differently, write its `.wire`.** `.wireEach` then leaves that member alone. Its options are its own: it takes none from `.wireEach`.
- **To deliver nothing from one member, say so** *(revised; the first draft had "write every other wire and no `.wireEach`")*:

```js
  .leave(<part2>.out.<port3>.<part>.<input>)    // this member goes nowhere, on purpose
```

- **Every member of a `to` family should be covered by a line**: its own `.wire`, a `.wireEach` of its family, or a `.leave`. A member no line covers is a warning that names it, with the three lines that would cover it; the Program still builds and runs, and nothing is delivered from that member. A member both wired and left is refused. *(ruled: a warning)*
- **The order of `.wire`, `.wireEach` and `.leave` does not matter.** *(revised: it was not said)*
- It takes a `to` family only. An `each` family names no inputs, so each of its wires is written.
- **Every Program a member names must be a part of this workbench Program** (the same value, handed to `.part`). A Program may be held by several Programs of one file; it is built once.

### An output known when the Program is built

A value output may take its value from the Program's record, not from the run's state:

```js
ports: { out: {
  <port4>: { seam: "<seam>", declared: (record) => <value>, note: "<what it is>" },
} },
```

- **`declared`** is a plain function of the built record (as a frame's `extent(record)` is), in place of `from`. It needs no `state` and no runtime. Its result must fit the seam: a list no longer than its max, a record with every field.
- It is a value output in every other way: a seam every package shares, a required note, the handle `<part>.out.<port4>`, and a workbench Program may wire it to a value input.
- **This is how your language says what another language's check may read of a Program.** Publish each fact a holder would need: the names it declares, their sizes, their kinds. A holder cannot read your record.

### Reading a held Program in a check

Every check of your Grammar has `ctx.programs` (the stage 2 section). `ctx.programs.<part>` is `{ name, dialect, out, in, frame, param, view }`:

```js
check(record, ctx) {
  const <p> = ctx.programs.<part>;
  <p>.out.<port4>.value                      // a `declared` output: the value for the Program as built
  <p>.in.<input>.fields                      // a port: { seam, kind: "event" | "value", fields: { <field>: { type, default? } }, note }
  <p>.out.<port1>.members                    // a family: { family: "each" | "to", of: "<ns>", note, members: { "<member>": <port> } }
  <p>.out.<port3>.members["<part>.<input>"].to   // a `to` member also has to: { part, side: "in", name }
}
```

- **There is no `record`.** A check reads what the held Program's language offers: its ports as data, and the values of its `declared` outputs.
- **A name the Program does not have is refused, never `undefined`.** `ctx.programs.<part>.out.<wrong name>`, a member the family lacks, or `.value` of an output that is not `declared`, stops the check with a diagnostic at your Grammar that lists the names there are. Do not guard a read with `?.` or `??`.
- **What you may list** *(revised: it was not said)*: `Object.keys(ctx.programs)`, `Object.keys` of a side (`<p>.out`) and of a family's `members`. A key that only some ports have (`fields`, `members`, `value`, a field's `default` or `options`) is tested with `in`: `"fields" in <port>`. Only a read by a name that is not there is refused.
- **A field** *(revised)* is `{ type: "<the seam type as text>", default?, options? }`. `options` is the list of values when the type is an enum (`'<a>' | '<b>'`): check against it and do not split `type`.
- **A family handle's record form** *(revised: it was not said)* is `{ part, side, name, family: true }`. A `to` member's `to` is `{ part, side: "in", name }`, with `member` too when the input it names is a member of an input family.
- A language that wires (a workbench language) reads a family's `members` to do what `.wireEach` means. How such a language's own slots become the kit's wires is not in this draft: until it is designed, the calls of "What a workbench Program writes" are the kit's.
- **A Program with a `required` input, built alone** *(revised: it was not said)*, builds and is checked, and does not run: a required input is refused (S113) only in a workbench Program that holds the Program and does not feed it.

### In a runtime

```js
step(state, { record, events, inputs }) {
  events.<port1>.<name1>.push(<rec>);                          // an `each` family: by the declared name
  events.<port3>[`${<h>.part}.${<h>.name}`].push(<rec>);       // a `to` family: <h> is a handle's record form, from your record
  inputs.<port2>.<name1>                                       // an input family: the value (or an Event input's records) per member
  …
},
events: { out: { <port1>: <max>, <port3>: <max> }, in: { <port5>: <max> } },   // each max is per member, per step
```

- `events.<port>` and `inputs.<port>` of a family hold one entry per member of the Program in force, and no other key.
- A lambda cannot read a family's input: hand a Kernel what it needs as an argument.

### What the kit checks

| Mistake | Code |
|---|---|
| `each` or `to` that is not a namespace name; both on one port; `to` on an input or with a `seam`; `each` on a value output; `declared` with a `from`, on an input, or on an Event or Draw output | D024, the malformed-port code |
| `each` or `to` naming a namespace your Grammar does not declare (with a did-you-mean); `to` naming one that is not a `program()` namespace, or that no `handle("in", { of })` argument of your Grammar uses | D031, the code for a Grammar that does not fit its Dialect's ports |
| A `declared` function that throws, or whose result does not fit the seam | D027, when a Program lowers, at your `defineDialect` line |
| A member the family lacks, as an argument | B003, with a did-you-mean and the members it has |
| A family where a port is taken, or a member where a family is taken | B004, naming what the place takes |
| A read in a check of a name `ctx.programs` does not have | a D code of its own, at your Grammar |
| A wire's two ends that do not fit; an input wired twice; a required member no wire feeds; a queue that can overflow | the wire's usual S codes (S2xx, S112, S113, S116), per member |
| A `to` member that no `.wire`, no `.wireEach` and no `.leave` covers *(ruled: a warning)* | a warning with an S code of its own: what the holder's Program says is sent is neither delivered nor left, with the lines that would cover it |
| A member both wired and left; `.leave` of something that is not a member of a `to` family *(revised)* | S codes of their own, and B004 |
| A `handle("in", { of })` place of a `to` namespace without `kind: "event"` *(revised)* | D031 |
| `.wireEach` of a family with no member | a warning with an S code of its own: it wires nothing |
| `.wireEach` of an `each` family, or naming a Program that is not a part | B004 and B003, as a wire's end is |
| A push to `events.<port>.<name>` where `<name>` is no member | an N code, as a push past the max is |

