# A recursive data shape for the Definition API: a draft

*2026-11-29, session 15, leaf `DhdhAm`. A design draft, not built and not ruled. It answers [the spike's](2026-11-29-workbench-as-a-dialect-spike.md) ruling 9 ("the API gains a recursive shape") and is stage 1 of [the workbench language plan](2026-11-29-workbench-language-plan.md). The part headed "The draft API" is written to be handed to blind agents before anything is built. Ben's rulings go in the last section.*

> **Built 2026-11-29 (leaf `jA3o7s`), as ruled below: the literal, `shapes`, D036, depth, and `listOf` with `min`.** What is built is in [kit/define's README](../kit/define/README.md) ("Named shapes, and a tree as an argument") and [kit/API.md](../kit/API.md) ▸ Arguments; the table under "What the kit does today" is the kit before the build (`node scripts/shape-probes/today.js` now prints the kit after it, with a section 5 on a named shape). Where the build says more than this draft: a value that holds itself is refused when it is met a second time, not at level 65 (a value holding itself twice would cost 2^64 matches first); too deep is said only of a value whose own level fits the shape; `depth` on a shape that does not hold itself, or above 64, is D011; a `listOf` with a `min` does not count as a way to stop (D036); D036's "no value ends" names only the shapes of the loop; and a `oneOf` picks its nearest form among the forms of the value's own kind, so a value that fits one branch but for one field is told that field. The message of question 6 is built as written, except that past the ceiling it reads `this <box> is 65 deep, and a <box> nests at most 64 (the kit's limit of 64)`.

## The recommendation

1. **Build it, as a named shape.** A Grammar gains one key, `shapes: { <node>: <shape> }`. Each key is a shape name, written wherever `"number"` may be: `data("<node>")`, `listOf("<node>")`. A shape holds itself by naming itself. There is no new helper.
2. **A tree is written as a nested literal.** Its address, site, override, write-back, refs and record are then what the kit already does for any nested argument value. The probe below shows all of them working four levels down today on a shape unrolled by hand. The build has to tie the knot and fix three things the probe found.
3. **Nested calls (`<row>(<column>(…), …)`) are not built in this stage.** They are designed in stage 2, beside Programs and handles as argument values, because what the blind designers passed into those calls were programs and handles. This is the recommendation Ben is most likely to overrule: see question 1.
4. **A nested value declares no names and opens no scope.** A `ref()` inside it resolves exactly as a `ref()` anywhere else in that call. A node that something else must point at is declared by a slot and held in the tree by name. So tree, flat or a mix is the language designer's choice.
5. **Two refusals.** A shape that cannot stop is `D036` at `defineGrammar`. A value nested deeper than the shape's `depth` (optional), or than the kit's ceiling of 64 levels, is `B004` at the call.

Named nodes plus `ref()` do **not** already say everything a recursive shape would: they cannot say "this is a tree". That is the case for building it, and it is measured below.

## What the kit does today

`node scripts/shape-probes/today.js` prints every line of this table (the probe is two files, `today.js` and `grammars.js`; the integrator filed them there from the drafter's `local/`).

| Case | What the kit answered |
|---|---|
| 1a, 1b. A shape object that holds itself, with or without a leaf to stop on | `RangeError: Maximum call stack size exceeded`, thrown inside `defineGrammar` |
| 1c. A construct that is its own parent | `D010 construct 'box' has parent "box", which is not another construct.` |
| 1d. This draft's form, `shapes` and `data("node")` | `D001 defineGrammar takes no key 'shapes'.` and `D011 … 'node' is not a shape name.` |
| 2a. A tree as a literal, against a shape unrolled by hand to three levels | builds; the record holds the value as written |
| 2b. `siteOf` at `arg.d.tree:0.items[1].items[1].items[0].size` | the call's line and the path; **no `min` or `max`**, though the leaf declares them |
| 2c. `run(fn, { args })` with that address | the value goes in four levels down |
| 2d. The same override, out of the leaf's bounds | `B004`, as the text would be refused |
| 2e. `writeBack` at that address | writes `size: 9` into the literal in place |
| 2f. A wrong type four levels down | `B004`, but the message repeats `fits none of its 2 forms; nearest:` once per level |
| 2g. A `ref()` inside the tree to a name declared after it | no diagnostics: it resolves forward |
| 2h. One level deeper than the hand-unrolled shape | `B004 … fits none of its 2 forms: { style: ref, … } \| { dir: enum, …, items: listOf }`, which does not say "too deep" |
| 3a, 3b. The same tree as nested calls of plain helpers that return the literal | builds the same record; the override still goes in |
| 3c. `writeBack` into it | `H011 the argument … is \`column(…)\`, not a literal` |
| 3d. A misspelled ref inside a nested helper call | `B003 … Did you mean 'plain'?`, pointed at the builder call's line, not the helper call's |
| 4a. Named nodes: a group inside itself, a leaf placed twice, a leaf placed nowhere | no diagnostics |
| 4b. Named nodes: a misspelled name | `B003 … there is no node 'aa'. Did you mean 'a'?` |

So today a tree of any fixed depth can already be written, addressed, overridden and written back. What is missing is only the way to say "and so on".

## What a tree says that named nodes do not

Named nodes with `ref()` are the existing alternative (`listOf(oneOf(ref("node"), …))`, the spike's `probes/api-limits.js`, cases 7a and 7b). The comparison:

| | Named nodes and `ref()` | A nested value |
|---|---|---|
| A misspelled node | B003 with a did-you-mean | cannot happen: there is no name to misspell |
| A node inside itself, placed twice, or placed nowhere | **accepted by the kit** (case 4a); the language author writes the checks | cannot be written |
| Something else points at a node (a wire, a weight, a text flow) | by its name | not possible; that node is declared by a slot and named in the tree |
| One node used in two places | by its name | not possible (a tree) |
| Reading order | bottom-up: every node is named before the page that holds it | top-down, as the page is described in words |
| Names an author must invent | one per node | none |
| Altering one node | one line, found by name | one place in a literal, found by path |

The second row is the measured cost. All three kit legs of [the design probe](2026-11-29-workbench-design-probe-findings.md) hand-wrote tree checks under codes of their own: Fable `E021` (holds itself, ends up inside itself), `E022` (placed twice) and `E025` (placed nowhere); Sonnet `E007`; Haiku `X005`. Reproduce with `grep -n "holds itself\|placed twice\|placed nowhere\|already placed" scripts/workbench-design-probe/runs/2026-11-29-kit-*/client.grammar.js`. The Sonnet leg's report says it: "Named parts work, but unplaced and doubly placed parts then have to be checked by hand."

**If this were not built**, an author would lose: a way to state that a structure is a tree, the three checks above for free, and top-down reading. They would keep everything else. The Fable leg said it "would likely keep named panes anyway", and that stays a fair choice: nothing here retires `ref()` or the flat form.

## The draft API

*This section is what a blind agent is given, with `kit/START.md` and `kit/API.md`. Words in angle brackets are yours to choose, as in those pages.*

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

### What to report

Whether you wrote your structure as a nested value, as named nodes that refer to each other, or as a mix, and why. Where a rule above made you guess. What you wanted to write and could not.

## The questions, with the options passed over

### 1. How the shape is named and referred to

| Option | Surface | Verdict |
|---|---|---|
| **A. `shapes: { <node>: … }`, named by its key as a string** | one Grammar key | **Recommended.** A shape name is already a string (`"number"`), and the Dialect's `types` already works this way ("declare once, name by key"). An unknown name already has its D011 and did-you-mean. Diagnostics can say `<node>`. It also names a shape two slots share |
| B. A `shape("<node>")` helper to refer to a `shapes` key | a key and a helper | Passed over: the helper says nothing the string does not |
| C. Let a JavaScript shape object hold itself (make case 1a work) | none | Passed over: it cannot be written as one expression (`const s = {}; s.k = listOf(s)`), a snippet cannot teach it with placeholders, and the shape has no name for a message |
| D. A thunk, `data(() => <shape>)`, or a `self()` helper | a helper or a new argument form | Passed over: no name for a message, and `self()` cannot say two shapes that hold each other |
| E. A construct that may be its own parent | `parent: [<root>, <self>]` | Passed over: in a chain, calling a parent's method ends the child, so `.<box>()` after a `<box>` cannot say whether it opens a child or a sibling without a closing call. D010 stays |

### 2. A literal, or nested calls

The three js-arm designers, free to write any JavaScript, wrote nested calls, not nested object literals (`column(row(editor(teacher), view(teacher.view('graph'))), problems(student))`: `scripts/workbench-design-probe/runs/2026-11-29-js-*/examples/4.js`). The free arm wrote tags and indentation, which say nothing about either. Both forms end as the same value in the record, so the question is only what the kit generates.

| Option | What it takes | Verdict |
|---|---|---|
| **A. The literal only, now; nested calls designed in stage 2** | nothing beyond `shapes` | **Recommended.** The leaves of every blind nested call are programs and handles as values, which stage 2 designs; a call form designed now would be designed again there. The record, the addresses and the checks are settled by the literal either way, so the call form can be added later without changing a record |
| B. The kit generates a function per named shape, as sugar for the literal: `shapes: { <row>: data({ … }, { call: ["<key1>", "...<items>"] }) }`, exported from the Grammar file | a second export from a Grammar file; a positional-to-key table; write-back taught to walk a call's arguments by that table; a second spelling of every tree | Passed over for this stage. It is the form to dogfood if Ben wants the tree-or-flat decision made on equal terms (question 1 for Ben) |
| C. A value-returning call declared like a slot (`args: [data(…), rest(data("<node>"))]`), its record `{ slot, args }` | a new kind of slot; a record of positions, not keys | Passed over: addresses read `.args[1].args[0]`, and a check reads `node.args[1]` where it would read `node.<items>` |
| D. Authors write their own helpers that return the literal | nothing | Works for building and overrides today (cases 3a, 3b) and loses write-back (3c). Not a design; the draft says so in one line |

### 3. The address and the site of a nested value

**Recommended: nothing new.** The address is the Argument address with a longer path, and the site is the builder call's place plus that path; `writeBack` walks the path through object and array literals (cases 2b, 2c, 2e). An override five levels down is one `run(fn, { args })` entry. Paths are positional (`[<i>]`), so inserting an earlier sibling renumbers the later ones; a call's `#<n>` already behaves the same way, for named nodes too.

Passed over: an address by a key inside the node (`<items>[id=<x>]`), which needs nodes to carry names (question 4); and a site per node, which needs the kit to see each node being made, which only a generated call could give (question 2, option B).

Three things the build must fix, each found by the probe:

- **Bounds through `oneOf` and a shape name.** `siteOf` returns no `min` or `max` for a leaf reached through a `oneOf` (case 2b), so a Grip on a nested number has no range. `boundsAt` must follow the branch the value took, and resolve names.
- **A misfit's message must not grow with its depth** (case 2f). Inside a named shape, B004 names the innermost place once.
- **Too deep is said as too deep** (case 2h), by the depth rule of question 6.

### 4. What a `ref()` inside a nested value resolves against

**Recommended: what it resolves against today.** The Program's namespace, forward or backward, or the nearest enclosing instance for a `name(ns, { within })`, taken from the call the value is an argument of (cases 2g, 3d). A nested value has no scope of its own, and `name()` inside a shape stays refused.

Passed over: `name()` inside a shape, so that a node in a tree declares a name. It would need a rule for uniqueness inside a value, a record key for a declaration that is not a call, and addresses by name. What would bring it back: a dogfood leg that needs to point at a node inside a tree and finds declaring that node by a slot too awkward. Page Layout is the likely one (text that flows from one box into another).

### 5. What the record holds

**Recommended: the value as written**, as `data()` records every value today (case 2a). No kind tag, no ids, no parent pointers. A shape name leaves no trace in the record.

Passed over: a flat table of nodes with kit-made ids and parent links (the record would no longer match the text, and a path address would mean nothing); a `kind: "<shape name>"` key added by the kit (kit vocabulary in the author's record, and wrong for a shape reached by two names).

One thing unchanged and worth knowing: a lambda inside a nested value gets its Ref id by its order in the call (`<tag>.<slot>[<n>]`), not by its path. A runtime that pairs a node with its lambda counts in walk order.

### 6. The depth bound and its diagnostic

| Option | Verdict |
|---|---|
| No bound | Passed over: a JavaScript value can hold itself (`a.<items>.push(a)`), and the matcher would overflow the stack, which is today's RangeError moved to the Program |
| A required `depth` on every self-holding shape, as `list(t, <max>)` requires its max | Passed over: a list's max is there because lowering allocates; a record value allocates nothing, and `listOf` has no max either |
| **A kit ceiling of 64 levels always, and an optional `depth` on the `shapes` entry** | **Recommended.** `data(<shape>, { depth: <max> })` is an option on an existing helper, valid only on a `shapes` entry |

The diagnostic is B004 (a value that does not fit its shape), at the builder call, so the override invariant holds with no new case:

```
B004 <root> '<name>', .<slot>: argument 1, key '<inside>', item 2, key '<inside>', item 1: this <box> is 4 deep, and a <box> nests at most 3 (depth: 3)
  tip: move it up a level, or raise depth in the Grammar's shapes
```

Past the ceiling the message says `the kit's limit of 64` and the tip says a value may not hold itself.

### 7. The D code for a shape that cannot stop

**Recommended: one new code, D036** (the next free number at commit `76e2d6a`; the `gaps` agent may take it first, so the build leaf takes whatever is free). `D036: "A shape that holds itself with no way to stop, or a shape object that holds itself"`. Three cases, each with its own fix:

- **No value ends**: every value of `<node>` must hold another. `fix: make the key optional ("<key>?"), hold it in listOf, or give its oneOf a branch without <node>`.
- **Nothing in between**: `<node>` is itself, or a `oneOf` with itself as a branch, with no key or list between. `fix: put "<node>" under a key or in listOf`.
- **A JavaScript shape object that holds itself** (today's RangeError). `fix: declare it in shapes and name it`.

Passed over: D011 (a malformed shape). It would do, but these are the refusals an author of a recursive shape meets first, and a code of their own gives the fix line something exact to say. A shape name that collides with a kit name stays D011.

## Seams for the build leaf

`kit/define/validate-grammar.js`: the `shapes` key, names in `checkShape`, D036 (a least fixpoint over the named shapes for "some value ends"; a walk that tracks the names and objects it is inside for the other two), and `refsIn` / `holdsLambda` / `refSpecsIn` made to stop on a name already seen. `kit/define/shapes.js`: `matchShape` resolves a name, counts depth, and reports the innermost misfit. `kit/define/sites.js`: `boundsAt` through names and `oneOf`. `kit/page/writeback.js`: nothing. `kit/docs/record.md` and `kit/API.md` ▸ Arguments: the rules above. `kit/define/record.js`: nothing found.

## Where this touches stage 2

- **A leaf.** Today a tree's leaf is plain data or `ref("<ns>")`. When a handle or a Program becomes an argument value, its spec must be allowed inside a shape, as `ref` and `lambda` are, so a tree's leaf can be `<part>.out.<port>`.
- **The call form.** Question 2's option B belongs with it: one design for "a call that returns a value an argument takes".
- **Write-back beside a value that is not a literal.** `writeback.js`'s `changedLiteral` skips what is not a literal, so a literal tree with handle leaves should stay writable at its literal leaves. Read, not run.

## What I did not verify

- Nothing in "The draft API" has been built or given to an agent.
- That a Grip's or Control's `to` can name a nested address in practice: a runtime that lays out a tree would have to keep each node's path in its state for the UI lambda to build the address from. Not tried.
- The D036 fixpoint and the depth count are specified here, not prototyped.
- The js legs were read at example 4 only, for the form of their nested calls.
- A `ref()` inside a nested value to a `name(ns, { within })` name: question 4's answer for it is read from `kit/define/README.md` ("Per-instance names"), not run.

## Questions for Ben

1. **Is a literal tree enough for stage 1?** I recommend yes, with nested calls in stage 2. The risk: the stage 1 dogfood then compares named nodes with `{ <columnKey>: [ … ] }` literals, not with the `column(…)` calls the js-arm designers reached for, and the tree-or-flat decision (`mfCMDO`) could be made against a form nobody would choose. Pick option B of question 2 instead if that decision should not wait for stage 2.
2. **May a node inside a tree declare a name?** I recommend no for now: a node something points at is declared by a slot. Page Layout may show that this is wrong.
3. **A kit ceiling with an optional `depth`, or a required `depth`?** And is 64 the number? I recommend the ceiling and the option.
4. **A new code, D036, or D011?** I recommend D036.
5. **Dogfood on paper first?** The local ruling says to dogfood before building. I recommend two Sonnet legs and a Haiku leg given "The draft API" alone, one of them Page Layout, asked to write a Grammar and three Programs they cannot run, and to say whether they chose a tree, names or a mix.

## Rulings

**Ben, 2026-11-29, session 15.** The integrator put the five questions to him with this recommendation: take the draft's answers on questions 2 to 5, and on question 1 build nothing until the paper dogfood of question 5 has run with both spellings of a tree in front of its legs (the nested literal, and option B's kit-generated call per named shape), since no blind designer wrote an object literal. Ben: "Yes, sounds good."

1. **Question 1 is not settled yet.** The paper dogfood runs first, with both spellings. Its packet is [scripts/shape-dogfood](../scripts/shape-dogfood/README.md); what it shows decides between option A and option B, and Ben rules then.
2. **A node inside a tree declares no name**, for now (question 2).
3. **A kit ceiling of 64 with an optional `depth`** (question 3).
4. **`D036`** for a shape that cannot stop (question 4).
5. **A paper dogfood before the build** (question 5): two Sonnet legs and a Haiku leg, one of them a page of boxes.

**2026-11-29, session 16.** Ben was shown [the paper dogfood's](2026-11-29-shape-dogfood-findings.md) recommendation on question 1 (build the literal first; design the call form properly and dogfood it again before building it) and replied "Let's continue!" without picking the other option. The integrator reads that as going ahead on the recommendation; it is his reading, not a quoted ruling, and the literal is what both options build first.

6. **The literal is built now** (leaf `jA3o7s`). **The call form is designed in the stage 2 draft** (leaf `hovFva`), beside Programs and handles as argument values, where it must answer how an options object is told from a first child, and it is dogfooded there before it is built. Ben would stop at the literal alone if a second spelling of every tree is too much surface; that choice is still open when the stage 2 draft comes to him.
7. **Depth is counted per shape name** (the integrator's decision; the dogfood asked whether shapes that hold each other count one level or two). A value of `<node>` that is inside *k* other values of `<node>` is *k* + 1 deep, whatever other shapes lie between. A shape's `depth` and the kit's ceiling of 64 both count this way. Passed over: counting every named shape on the path, under which a page of rows and columns would be 2 deep per visible level.
8. **`listOf(<shape>, { min })` is built with the shape**, as `rest(spec, { min })` was. **The helpers the legs asked for** (a walker over a nested value, an error at a nested node, "each declared name is used exactly once") **are not in the build leaf**: they are drafted and dogfooded as their own leaf, since each is new surface.
9. **A second ceiling bounds all shapes together** (2026-11-29, session 17; **the integrator's decision, not Ben's**, from the independent review's finding that ruling 7 leaves the stack unbounded: leaf `I9Hcc8`). Ruling 3's ceiling of 64 and ruling 7's per-name counting stand. Beside them a named value more than `NESTING_CEILING` = 512 shapes down from its argument's spec is B004, refused as the per-name ceiling refuses; every shape on the way counts one (a name, an object, a list, a record, a `oneOf`, a `data()`). The builder chose the unit and the figure: shapes rather than levels of named values, because the matcher goes down one call per shape and a Grammar may spend two or eleven of them per level, and 512 as half of the 1,090 at which V8's default stack overflows with cold code ([kit/define](../kit/define/README.md), "Depth", has the six measurements and the command). Passed over: a count of named levels (256 was tried: a `oneOf` of two named shapes overflows at 230 levels cold, and a `oneOf` three names deep at 100, so no figure of at least 64 has headroom for every Grammar). It costs a Grammar whose one level is eleven shapes its last 18 levels of one name (46 of 64); Ben may prefer another unit or figure.

> **Ruled and widened, 2026-11-29** ([the shared-values draft](2026-11-29-shared-values-in-a-match-draft.md), leaf `gB1mZn`): Ben ruled shapes and 512, asked of every shape, named or not. Measured with that build, the stack overflows from 1,015 shapes, and the heaviest way of nesting reaches 46 levels.
