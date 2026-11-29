# A draft addition to the Definition API: shapes with a name

*This is a draft. It is not built: nothing here can be run or checked. Everything in `docs/kit/` is the kit as it is today.*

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

### A call for a named shape

A named shape that is an object may also be given a call, so a nested value can be written as nested calls:

```js
shapes: {
  <box>: data({ <field>: "number", "<style>?": ref("<ns>"), "<inside>?": listOf("<box>") }, { call: ["<field>", "...<inside>"] }),
  <row>: data({ <rowKey>: listOf("<cell>"), "<field>?": "number" }, { call: ["...<rowKey>"] }),
},
```

- **`call` lists the shape's keys in the order the call takes them.** A key written `"...<key>"` goes last and takes the rest of the arguments as its list. A key the list leaves out is given in a plain object as the call's first argument: `<box>({ <style>: "<name1>" }, <n>, …)`.
- **The Grammar file exports the calls** beside the builder: `export const { <box>, <row> } = <builder>.shapes;`. A Program imports them with the builder.
- **A call is the literal.** `<box>(<n>, <box>(<n>), <box>(<n>))` is exactly `{ <field>: <n>, <inside>: [{ <field>: <n> }, { <field>: <n> }] }`: the same record, the same address, the same checks, the same depth. A Program may write either, or mix them.

The document of boxes above, written as calls:

```js
export default ($) => <builder>("<name>")
  .<slot1>("<name1>", { <…> })
  .<slot2>(<box>(<n>,
    <box>({ <style>: "<name1>" }, <n>),
    <box>(<n>,
      <box>(<n>),
      <box>({ <style>: "<name1>" }, <n>))));
```
