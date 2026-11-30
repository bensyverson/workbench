# A draft addition to the kit

`kit/workbench` is not built: the file this page describes, the page tree and `hits` cannot be run yet. What it says of a package's own declarations (ports, frames, Controls, a runtime, `ctx.programs`, `ctx.warn`) is the kit as the pages under `docs/` teach it, except where it names `hits`. Words in angle brackets are yours to choose, as in those pages.

### A workbench is one file

A workbench runs Programs of several packages together. It is one Program file, written in the kit's own workbench language:

```js
import { workbench, page } from "kit/workbench";
import { <builder1> } from "<package1>";
import { <builder2> } from "<package2>";

export default ($) => {
  const <part1> = <builder1>("<part1>").<…>;           // each part: a Program of its own package, as its reference says
  const <part2> = <builder2>("<part2>").<…>;
  return workbench("<name>")
    .part(<part1>).part(<part2>)
    .wire(<part1>.out.<output>, <part2>.in.<input>)
    .show(<part2>);
};
```

- **The file imports `kit/workbench` and its packages by name**, and nothing else.
- **The file's Program is the one it returns**, and it must be the workbench Program. Every other Program the code opens must be handed to `.part`, or held by a Program that is. One that is opened and handed to nothing is refused. A held Program whose ports you wire or whose views you show must be handed to `.part` as well: holding does not run it.
- **`<name>`** is lowercase letters, digits and `-`.
- **A part's name is its Program's opening name**: a JavaScript identifier, unique in the file (B002), and not `page`.
- **A workbench has no params.** `$` belongs to each part: a part's lambdas read their own. Build-time code that reads `$` is refused.
- **The order of the calls does not matter.** A wire may come before its parts.
- Nothing runs because two Programs are in one file. A value or an Event crosses only on a wire this file states.

### The calls

```js
return workbench("<name>")
  .part(<part>)                                                          // once per part
  .wire(<part1>.out.<output>, <part2>.in.<input>)                        // an output to an input
  .wire(<part1>.out.<output>, <part2>.in.<input>, { rename: { <field1>: "<field2>" }, set: { <field3>: <value> }, delay: true, overflow: "<keepLast | keepFirst>" })
  .wire(<part1>.out.<output>, <part2>.param.<param>)                     // a value output sets a param; no options
  .wire(page.out.<control>, <part2>.in.<input>)                          // a Control the person plays
  .wireEach(<part1>.out.<family>, { <wire options> })                    // every remaining wire of a `to` family (kit/API.md, "Port families"); the options are optional
  .leave(<part1>.out.<family>.<part2>.<input>)                           // this member goes nowhere, on purpose
  .edge(<part1>.frame.<frame1>, <part2>.frame.<frame2>, { scale: <n>, offset: [<x>, <y>] })   // or "fit", or { scale: <n>, anchor: <anchor> }
  .clock("<display | none>")                                             // at most once; "display" when left out
  .show(<cell>);                                                         // once, required
```

- **Every port, frame, param and view is named by the part's own handle**, never by text. A name the part lacks is B003 with a did-you-mean and the names it has. A handle of a Program you did not hand to `.part` is B003.
- **A wire** is checked field by field against both seams, and both sides are printed when it is refused. An input takes one wire.
- **An edge** `.edge(<a>, <b>, …)` says where frame `<a>` sits in frame `<b>`: a point `p` in `<a>` is `p × scale + offset` in `<b>`. `scale` and `offset` are each a number for every axis, or one per axis (`[<x>, <y>]`). `"fit"` puts `<a>`'s extent inside `<b>`'s with **one** scale for all axes, centered: it does not stretch. It is `.edge`, not `.frame`: every builder has `.frame` already, for its handles.
- **A family's member** is named through the family: `<part>.in.<family>.<member>`, `<part>.out.<family>.<member>`.
- **`.clock("none")`** is a workbench with nothing to animate: the run makes one instant at 0, at which every part steps once (so a value output reaches its consumer), and then steps only when an input arrives.
- Wire options, edges and anchors mean what `kit/API.md`, "Seams", says of them (`rename`, `set`, `delay`, `overflow`; `"fit"`, `scale` with `offset`, and `anchor`).

### The page

`page` is not a part and is not handed to `.part`. `page.out.<control>` names a Control that a part's package declares in its UI, and may be written only as a wire's first argument.

- `page.out.<control>` into a part that declares `<control>` plays that part's Control.
- `page.out["<part>.<control>"]` names one part's own Control outright, to feed another part from it.
- A name no part's UI declares is refused, with the Controls there are.
- A Control whose input nothing wires is a warning: the person cannot play it.

### The page tree

`.show` takes one value: what the page shows.

```js
.show({ dir: "<row | column>", items: [
  { share: <n>, cell: { stack: [<part1>.view.<view1>, <part2>.view.<view2>] } },
  { share: <n>, cell: { tabs: [<part2>.view.<view3>, <part1>, "<generated view>"] } },
] })
```

| A cell is | Written | Means |
|---|---|---|
| a view | `<part>.view.<view>` | one view its package's UI declares |
| a part | `<part>` | that part as its own package lays it out |
| a generated view | `"<generated view>"`, one of `editor diagnostics controls params readouts traces state text` | a view the page makes itself |
| a split | `{ dir: "<row | column>", items: [{ share: <n>, cell: <cell> }, …] }` | two or more cells side by side; each `share` is a positive relative size |
| tabs | `{ tabs: [<cell>, …] }` | one cell at a time |
| a stack | `{ stack: [<item>, <item>, …] }` | two or more views in one box, the first at the bottom |

- **A stack holds views only**, each with a 2-D frame. Its box is the bottom view's frame. Every other view is placed by the frame path from its frame to the bottom one's, so relate the two frames with `.edge`.
- **A view is placed once.**
- **Write the tree as a literal at the call.** The page edits a `share` in place; a piece held in a `const` still builds and cannot be edited from the page.

### A stacked view and the pointer

A stack's item is a view, or a view with one setting:

```js
{ stack: [<part1>.view.<view1>, { view: <part2>.view.<view2>, hits: "<marked | all | none>" }] }
```

| `hits` | The pointer |
|---|---|
| `"marked"` | only the view's marked elements take it; elsewhere it reaches the view beneath. This is what a view has when nothing says otherwise |
| `"all"` | the view takes every hit in its box |
| `"none"` | the view takes no hit, its marked elements included |

- **A marked element** carries `wb-grip` or `wb-control`, or is a native control or link (`button`, `input`, `select`, `textarea`, `a` with an `href`, or anything with `tabindex` or `contenteditable`).
- **A package may give a view its own default** in its UI: `views: { <view>: { <…>, hits: "<marked | all | none>" } }`. The workbench file's `hits` wins over it.
- Outside a stack a view takes hits as any element does, and `hits` is refused.

### What the kit checks

| Mistake | Code |
|---|---|
| Two parts of one name; a Program handed to `.part` twice | B002 |
| A handle of a Program not handed to `.part`; a port, frame, param or view the part lacks | B003, with a did-you-mean |
| Text where a handle goes; the wrong kind of handle; a malformed option, edge or tree | B004, naming the place |
| A Program opened and handed to nothing; a file that does not return its workbench Program | B020, B017 |
| A member of a `to` family both wired and left; `.leave` of something else; a member no line covers (a warning); `.wireEach` of a family with no member (a warning) | S124 to S127 |
| A Control no part declares | S111 |
| An input wired twice; a required input with no wire; a part wired to itself; a loop with no delayed wire | S112, S113, S114, S115 |
| Two seams that do not fit | S201 to S208 |
| Frames with no path between them, or two paths that disagree | S251 to S257 |
| A queue that can overflow; `.clock("none")` beside a part that must tick | S116, S123 |
| A view placed twice; a stacked view with no frame | S405 |
| A handle read, compared or tested as a value in the file's code | S301 |

A warning does not stop the build.

### If you are writing a package, not a workbench

You write no workbench code and need none to be composable. A workbench's checks read only what your package declares:

| So that a workbench can | Declare |
|---|---|
| wire your ports | each port's `seam` and `note`; on an input, `required: true` or a `default`; on an Event input, its `delivery` |
| relate your frames and stack your views | each frame's `dims` and `extent(record)`; the Dialect's `edges(record)`; each view's `frame` |
| let a person play your Controls | each Control, named by the Event input it plays, in `defineUI` |
| size your queues and choose a clock | your runtime's `clock(record)` and its per-step `events` maxes, in `defineRuntime` |
| read a fact of your Program in its own checks | a `declared` output (`kit/API.md`, "Port families") |
| reach what is under your view in a stack | nothing, or `hits` on the view |

Another language's check reads these as `ctx.programs.<part>` (`kit/API.md`, "A check that reads a held Program"), which also has, for an input, `required`, `default` and `delivery`; for a frame, `extent` (the box for the Program as built, absent when you declare none); and `edges`.

A check of yours may warn: `ctx.warn("<code>", "<message>", { at, tip })`, as `ctx.error`, and the Program still builds.

