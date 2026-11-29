# A draft addition to the kit

None of this is built. Words in angle brackets are yours to choose, as in the kit's pages. Part 1 lets an argument be a nested value; part 2 lets an argument be another language's Program, or a handle of one, and lets a nested value be written as calls. `program` and `handle` are imported from `"kit/define"` beside `name`, `ref` and `data`.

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


### A Program as an argument

A language may take another language's Program as an argument:

```js
<slot1>: { kind: "decl", args: [program("<ns>")] },                       // .<slot1>(<part>)
<slot2>: { kind: "decl", args: [program("<ns>"), data({ <…> })] },        // .<slot2>(<part>, { <…> })
```

- **The value is a builder chain**: what another package's builder returned, `<builder2>("<part>").<…>`, held in a `const` or written in place. Anything else is B004.
- **It declares the Program's opening name in `<ns>`**, as `name("<ns>")` would: unique (B002), and a JavaScript identifier (B004). Your Grammar says nothing about which language the Program is in; refuse the wrong kind in a check (below).
- **The record** keys the slot by the Program's name, as after `name()`. The Program's own entry is `{ dialect: "<its Dialect's name>" }`: the value under its name when `program()` is the slot's only spec, else the first item of the list of that call's arguments. The Program's record is not in yours.
- **The kit builds and checks the Program with its own Grammar**, once, and reports its diagnostics with yours, each at its own line. If it does not build, yours is not built, and nothing that names it is judged.
- **A Program is always named by its value**, never by text. Inside a shape, `ref("<ns>")` of a namespace that `program()` declares takes the Program: `{ <key>: <part> }`. Its record form is the name. `"<part>"` there is B004, with the fix.

### A handle as an argument

Every builder has `.out.<port>`, `.in.<port>`, `.frame.<frame>`, `.param.<param>` and `.view.<view>` (API.md ▸ Seams, "Handles"). A slot may take one:

```js
<slot3>: { kind: "decl", args: [handle("out", { of: "<ns>" }), handle(["in", "param"], { of: "<ns>" }), opt(data({ <…> }))] },
<slot4>: { kind: "decl", args: [data({ <key>: handle("in", { of: "<ns>", kind: "event" }), <field>: "number" })] },
```

- **`handle(<side>, { of: "<ns>" })`**: `<side>` is one of `"out" "in" "frame" "param" "view"`, or a list of them. `of` is required: the namespace a `program()` of yours declares. `kind: "event"` or `"value"` narrows an `out` or `in` (as `ref("in", { kind })` does).
- **The kit checks it at the call.** Not a handle: B004 (text such as `"<part>.out.<port>"` gets the fix to write the handle). A side the place does not take: B004, naming both. A Program this one does not hold in `<ns>`: B003, resolved forward. A member the part's Dialect does not declare: B003, with a did-you-mean and the members it has.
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

- **`ctx.programs.<part>`** is `{ name, dialect: "<Dialect name>", record, out, in, frame, param, view }`. `record` is the Program's built record. Each side is an object by member name: a port is `{ seam: "<seam as text>", note }`, a frame `{ dims }`, a param its declaration, a view `{ label, frame }`.
- It holds the Programs this Program holds, whatever their order in the file. A check runs only when every one of them built.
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

- **The file's Program is the one the function returns.** Every other Program the code opens must be handed to a `program()` argument of a Program of this file. One that is opened and never handed over is B016.
- **`$` is the returned Program's params.** A lambda reads its own Program's `$`, as before. Build-time code may not read a held Program's param: set what the held Program needs with a literal.
- The file's top-level `const`s and helpers are visible to every Program's lambdas.
- **Holding is not running.** A Program your Program holds is built and checked; your runtime is not handed it and nothing steps it. Programs run together when a workbench Program holds them all and wires them.

### A member of something your own Program declares

A member of a held Program is a handle. A member of a thing your own Program declares (a `<column>` of a `<table>`) has no helper: take `{ <thing>: ref("<ns>"), <member>: "string" }` and check the member in the construct's `check`, placing the error with `at` (API.md ▸ Slot options).

### A call for a named shape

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
