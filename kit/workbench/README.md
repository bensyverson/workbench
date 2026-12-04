# kit/workbench: the workbench language

A workbench runs Programs of several packages together. It is one Program file in the kit's own language: a Dialect with no lambdas (data only) and a Grammar whose root check is the analysis. The check reads each held Program, plans every wire as data, and keeps the composed record beside the record it builds. It runs nothing: [kit/run](../run/README.md) runs the composed record. Design: [the workbench Dialect draft](../../project/2026-11-29-workbench-dialect-draft.md). The page and `wb` load it ([kit/page/host](../page/host/README.md), "Loading"); what the check keeps, and what a run does with it, is [record.md](record.md). No Node built-ins.

Words in angle brackets are yours to choose.

## A workbench is one file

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
- **The file's Program is the one it returns**, and it must be the workbench Program. Every other Program the code opens must be handed to `.part`, or held by a Program that is. One handed to nothing is refused (B020). A held Program whose ports you wire or whose views you show must be handed to `.part` as well: holding does not run it.
- **`<name>`** is lowercase letters, digits and `-`.
- **A part's name is its Program's opening name**: a JavaScript identifier, unique in the file, and not `page` or a generated view's name.
- **A workbench has no params.** `$` belongs to each part: a part's lambdas read their own. Build-time code that reads `$` is refused.
- **The order of the calls does not matter.** A wire may come before its parts.
- Nothing runs because two Programs are in one file. A value or an Event crosses only on a wire this file states.

## The calls

```js
return workbench("<name>")
  .part(<part>)                                                          // once per part
  .wire(<part1>.out.<output>, <part2>.in.<input>)                        // an output to an input
  .wire(<part1>.out.<output>, <part2>.in.<input>, { rename: { <field1>: "<field2>" }, set: { <field3>: <value> }, delay: true, overflow: "<keepLast | keepFirst>" })
  .wire(<part1>.out.<output>, <part2>.param.<param>)                     // a value output sets a param; no options
  .wire(page.out.<control>, <part1>.in.<control>).wire(page.out.<control>, <part2>.in.<control>)   // one Control shared by two parts; one part's own needs no wire
  .wire(page.out["<part1>.<control>"], <part2>.in.<input>)               // feed another part from one part's own Control
  .hide(<part2>.in.<control>)                                            // that input gets no Control
  .wireEach(<part1>.out.<family>, { <wire options> })                    // every remaining wire of a `to` family; the options are optional
  .leave(<part1>.out.<family>.<part2>.<input>)                           // this member goes nowhere, on purpose
  .edge(<part1>.frame.<frame1>, <part2>.frame.<frame2>, { scale: <n>, offset: [<x>, <y>] })   // or "<fit | stretch>", or { scale: <n>, anchor: <anchor> }
  .clock("<display | none>")                                             // at most once; "display" when left out
  .show(<cell>);                                                         // what the page shows ("The page tree"); once, required
```

**Every port, frame, param and view is named by the part's own handle**, never by text. A name the part lacks is B003 with a did-you-mean and the names it has; so is a handle of a Program you did not hand to `.part`.

## Wires

A wire is checked field by field against both seams, and both sides are printed when it is refused. An input takes one wire; an output or a Control may feed any number of inputs.

**Two sources into one input are S112**, for an Event input as for a value input, and a workbench file cannot merge wires, compute between parts or add an input. It can be done where the consumer's package declares that input as a [port family](#port-families): declare a member in the consumer's Program for each source and wire each into its own. Where the package declares none, the package has to change.

| Option | Means |
|---|---|
| `rename: { <producer field>: "<consumer field>" }` | renames record fields, as data: an Event's record, a record value, a list's items |
| `set: { <consumer field>: <value> }` | a wire constant: a number, `true` or `false`, a string, or a list of these. A field the consumer's record takes and the producer does not send (S207, S208) |
| `delay: true` | the consumer reads the previous instant's snapshot, which breaks a loop of wires (S115). On an Event wire the consumer takes only records stamped before its instant |
| `overflow: "keepLast" \| "keepFirst"` | an Event wire only: what a step cannot take is dropped, the newest or the first kept |

- **A producer's extra fields are dropped**, and the plan lists them. A consumer field with a default that the producer lacks is filled with it; where a dropped field of the same kind could stand in for it, S206 warns.
- **A param wire** (`.wire(<part1>.out.<output>, <part2>.param.<param>)`) compares the output's seam with the seam the param's declaration gives (`f64`, `bool`, `str`, or the enum of its `options`), takes no options, and applies between instants, only when the value changes. A part wired to its own param, or a loop of param wires alone, is S117.
- **A `declared` output** is read from the producer's record with no step of it, so a loop through one is no S115.
- **A part wired to itself** is S114: a loop inside a part is its Dialect's business.

### Port families

A Dialect may declare a port with members ([API.md](../API.md), "Port families"). A member is named through its family and is a port of its own to every check:

```js
.wire(<holder>.out.<family>.<part>.<input>, <part>.in.<input>)     // a `to` member, to the input it names, or to any that fits
.wire(<part2>.out.<output>, <holder>.in.<family2>.<name>)          // into a member of an input family
.wireEach(<holder>.out.<family>, { <wire options> })               // every member no .wire starts from and no .leave names
.leave(<holder>.out.<family>.<part2>.<input>)                      // this one goes nowhere
```

- Every Program a member names must itself be a part, the same value, handed to `.part`.
- `.wireEach` takes a `to` family, once per family. Of a family with no member it warns (S127).
- A member no line covers warns (S126); one both wired and left is S124.

## Edges

`.edge(<a>, <b>, <edge>)` says where frame `<a>` of one part sits in frame `<b>` of another: **a point `p` in `<a>` is `p × scale + offset` in `<b>`**. The kit converts each tagged value of a wire along the path between its frames (the Dialects' own `edges`, then yours, run backward where needed).

| `<edge>` | Means |
|---|---|
| `{ scale: <n>, offset: [<x>, <y>] }` | `scale` and `offset` are each a number for every axis, or one per axis (`[<x>, <y>]`). `offset` may be left out |
| `{ scale: <n>, anchor: <anchor>, offset?: … }` | the kit computes the offset from both frames' extents. `<anchor>` is `"min"`, `"center"` or `"max"`, an array of one per axis, or `{ from: <anchor>, to: <anchor> }` (this point of `<a>` on that point of `<b>`). `offset` is a nudge after. Where y grows downward, `"min"` is the top |
| `"fit"` | puts `<a>`'s extent inside `<b>`'s with **one** scale for all axes, centered: `<a>`'s aspect is kept, so one axis may not reach `<b>`'s ends |
| `"stretch"` | maps `<a>`'s extent onto `<b>`'s with a scale **per axis**, min to min and max to max: it covers `<b>`'s whole extent whatever the two aspects |

- **Which word.** `"fit"` where `<a>`'s shape must be kept (a square cell stays square). `"stretch"` where each axis of `<a>` stands for that much of `<b>`'s axis: a cursor, ruler or band drawn in a frame of another aspect.
- **A word takes no `scale`, `offset` or `anchor`**: all of it comes from the two extents, which are of the same dims (S256). An extent has `max` above `min` on every axis (D030 refuses a flipped or zero-width one), so neither word mirrors; to mirror, write a negative `scale`.
- **Under `"stretch"` between different aspects** a vector scales per axis, and a quantity (a length) cannot cross (S254).

It is `.edge`, not `.frame`: every builder has `.frame` already, for its handles. A second path between two frames must agree with the first (S253). `"fit"`, `"stretch"` and an anchor are computed again when a rebuild changes an extent (`replan`).

## The clock

`.clock("display")` (the default) steps the run on display frames. **`.clock("none")`** is a workbench with nothing to animate: the run makes one instant at 0, at which every part steps once (so a value output reaches its consumer), and then steps only when an input arrives. A part that must tick beside it is S123. `"audio"` is designed and not built (S122).

A part's runtime says when it steps (`clock(record)`, [API.md](../API.md), "A runtime"). One that cannot be read for the record the part built is S128, at the part's `.part`, under either source.

**An example run alone** (`presetOf`) writes no `.clock` call, so the check reads the clock off the part's runtime (`demandOnly`, [whole.js](whole.js)): a preset whose every part's `clock(record)` is `{ demand: true }` is composed with clock `"none"` (no scrubber, only the start checkpoint), and one with a tick or frame part keeps `"display"`. A workbench file is never marked as alone, so its own `.clock` call, or the default `"display"`, is what it says. `wb check` and `wb run` read the same record, so they agree with the page.

## The page

**The person plays every Control without a wire for it.** An Event input that a part's UI declares a Control for, and that no wire feeds, is played from the page by that part's own Control, with its own value, form and range, named `<part>.<control>` on the page. Write a wire only to share a Control, to feed an input from somewhere else, to give a page wire options, or (after `S129`) to say which parts keep a key; `.hide` takes a Control away.

`page` is not a part and is not handed to `.part`. `page.out` may be written only as a wire's first argument.

| To | Write | Means |
|---|---|---|
| play a part's own Control | nothing | `<part>.<control>` plays `<part>.in.<control>`; the composed record lists the wire |
| share one between parts | `.wire(page.out.<control>, <part1>.in.<control>).wire(page.out.<control>, <part2>.in.<control>)` | one Control, `<control>`, whose declarations must be equal (S119). A part with no such wire keeps its own |
| feed an input from another part | `.wire(<part1>.out.<output>, <part2>.in.<control>)` | replaces the automatic wire: that input has no Control. An input takes one wire (S112) |
| feed another part from one part's own | `.wire(page.out["<part1>.<control>"], <part2>.in.<input>)` | `<part1>.<control>` plays both its owner's input and this one; `<part2>.in.<input>` has no Control of its own |
| take a Control away | `.hide(<part>.in.<control>)` | no Control and no wire, and its keys are free |

- **A hidden input reads what its Dialect gives an unwired one** (an Event input: no records), which need not be the Control's `value`. Hiding an input a page wire feeds, one no Control plays, or one input twice is S102. A Control with `to` has no input, so it can be neither hidden nor shared.
- **A view's send to a Control the file took away is dropped**: its input is hidden, or fed by a part's output or another part's Control. The drag or button does nothing, with no error, and `wb check` says nothing of it (no W009), since the file's author cannot edit the package's view. So feeding `<part1>`'s Control into `<part2>` leaves `<part2>`'s own drag for that input dead, and an id its record carries counts in `<part1>`. A view that names a Control its package does not declare, or another part's by page name, is still refused (N013).
- **Hiding a part's own input does not remove a Control another wire still takes.** With `.hide(<part1>.in.<control>)` and `page.out["<part1>.<control>"]` wired into `<part2>`, `<part1>.<control>` stays on the page, and `<part1>`'s view still plays it.
- **A keyed Control (`each`), one with `to` and a `record` Control are always their part's own**: none of them is shared. A `record` Control's seam names its part's frames, so a wire from it to its own part converts nothing, and one to another part converts from the owner's frames.
- **`page.out.<control>` names the shared Control, or the part's own in a wire into a part that has its own** (keyed, with `to`, a `record` Control, one some wire names as `page.out["<part>.<control>"]`, or the automatic one in a wire into its own input). Into **another** input of a part whose own is only automatic, it is the shared Control, and the part's own input keeps its automatic one; the part then counts as sharing the name (S119). In a wire into a part that declares no `<control>`, with no part sharing the name, it is S111, which lists each part's `page.out["<part>.<control>"]`.
- **Two parts of one package** each get their own Controls, keys included, so a package with keys, used twice, is S129 until the file says what the keys do.

### Keys

A key two Controls of different parts claim is **S129, an error, when either is automatic**: the kit picks for nobody who has said nothing. Answer it in one of three ways:

1. share them, when they have one name and equal declarations: `.wire(page.out.<control>, <part1>.in.<control>).wire(page.out.<control>, <part2>.in.<control>)`
2. hide one: `.hide(<part2>.in.<control>)`
3. write each one's own wire, `.wire(page.out["<part>.<control>"], <part>.in.<control>)`: the part handed to `.part` first takes the key (S121, a warning)

One part clashes with itself the same way when `page.out.<control>` goes into another of its inputs: the shared Control and its own claim the same keys. The answers are the first two (writing its own wire would turn the other wire into its own). So S129 never offers the third where a part it would name takes the shared name into another input, whichever Control the clash is with.

Where every Control that claims a key is taken by a written wire, or both are one part's own (its package's choice), it is S121 alone: the one declared first takes it, and the order of the `.part` calls is the order of declaring; a shared Control is declared by the first part that shares it. A gamepad or MIDI binding plays every Control that declares it. The file cannot change a key: that takes a package that declares another code, or a host's key map. A Control nothing takes holds no key.

### A wire the file need not write

A wire that says only what happens without it is **S130, a warning: delete it**. That is a wire with no option from a part's own Control into its own input, or from a shared name that reaches that one input and nothing else (deleting that one renames the Control from `page.out.<control>` to `page.out.<part>.<control>`, so change what sends to it by name). A wire that answers a key clash (3 above) is not one, nor is the one wire that writes `page.out["<part>.<control>"]` while a `page.out.<control>` into another input of that part means that Control because of it.

A name no part's UI declares is refused (S111), with the Controls there are.

## The page tree

`.show` takes one value, a cell: what the page shows.

```js
.show({ dir: "<row | column>", items: [
  { share: <n>, cell: { stack: [<part1>.view.<view1>, <part2>.view.<view2>] } },
  { share: <n>, cell: { tabs: [<part2>.view.<view3>, <part1>, "<generated view>"] } },
] })
```

| A cell is | Written | Means |
|---|---|---|
| a view | `<part>.view.<view>` | one view its package's UI declares |
| a part | `<part>` | that part as its own package lays it out: its UI's `layout`, or its views in tabs |
| a generated view | `"<generated view>"`, one of `editor diagnostics controls params readouts traces state text` | a view the page makes itself |
| a split | `{ dir: "<row \| column>", items: [{ share: <n>, cell: <cell> }, …] }` | two or more cells side by side; each `share` is a positive relative size |
| tabs | `{ tabs: [<cell>, …] }` | one cell at a time |
| a stack | `{ stack: [<item>, <item>, …] }` | two or more views in one box, the first at the bottom |

- **A stack holds views only**, each with a 2-D frame. Its box is the bottom view's frame. Every other view is placed by the frame path from its frame to the bottom one's, so relate the two frames with `.edge`. With no path it is S251, whose fix is the `.edge` call.
- **A view is placed once**, and so is a generated view.
- **A part shown alone with no views** is shown by its Dialect's text; inside a tree it is refused.
- **Write the tree as a literal at the call.** The page edits a `share` in place (its Argument address is `<name>.show:0.items[<n>].share`); a piece held in a `const` still builds and cannot be edited from the page.

### A tool's view

A **tool** ([API.md](../API.md#definetool-a-package-that-is-a-tool)) is imported by its export's name and placed as `<tool>.view.<view>`, once, in a split or in tabs. It is no part: not handed to `.part`, nothing wired to or from it. A stack takes no tool's view (S405), and a tool handed to `.part` is refused (B004). A placed tool whose name is also a part's is S405.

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

- **A marked element** carries `wb-grip`, `wb-drag`, `wb-control`, `wb-param` or `wb-edit` (and, while its view's drag is held, `wb-over`), or is a native control or link (`button`, `input`, `select`, `textarea`, `a` with an `href`, or anything with `tabindex` or `contenteditable`).
- **A package may give a view its own default** in its UI: `views: { <view>: { <…>, hits: "<marked | all | none>" } }`. The workbench's `hits` wins over it.
- Outside a stack a view takes hits as any element does, and `hits` is refused.

It serves a label over a chart (the label has no marked element, so the chart's Grips stay reachable with nothing written) and a playhead over a piano roll (the playhead's Grip is marked; a click anywhere else reaches the roll).

**In the composed record** `layout` is the tree as data: `{ kind: "split", direction, fractions, items }`, `{ kind: "tabs", items }`, `{ kind: "stack", items }`, and the leaves `{ kind: "view", part, view, element, module, label, frame, render?, fit? }` and `{ kind: "generated", name }`, and a tool's `{ kind: "tool", tool, view, label, panel }`. Every view of a stack has `hits`, resolved; all but the bottom one also have `from` and `to`, the frame ids its placement runs between. `show` is the part a bare part names, else null.

## Building one, for a host

| Export | Does |
|---|---|
| `workbench` | the builder. A file is built by kit/define's `run`, as any Program file; `.check()` and `.build()` work too |
| `page` | the word `page.out.<control>`, which is `{ control: "<control>" }` |
| `isWorkbench(record)` | whether a built record is a workbench's (its Grammar, by identity: another Grammar over its Dialect makes none) |
| `composedOf(record)` | `{ composed, plan }`: what kit/run runs, and each wire's conversions as text. It throws for another record |
| `presetOf(chain, { name?, wirePage? })` | a package's example alone as a workbench: the part shown, its Controls played as in any workbench, with no page wire written; `wirePage: false` hides them all, as a test's run needs. The check's diagnostics of it are at the example's opening. The part's record in `composed` is the one the build made (`run`'s `programs`). Its check knows the example runs alone: an unfed required value input is a warning (S113) where its seam type has a zero, and the composed record says `alone: true`. A Program whose name no part may have is held under a safe one (the composed part's `program` is its own), which renames the part of the chain handed in |
| `replan(composed, framesOf)`, `planOf`, `ANCHORS` | conversions planned again after a rebuild |
| `stackPlan(composed, <stack node>, framesOf)` | where each view of a stack sits in its box, as fractions of it (`flip` per axis where the edge mirrors): `{ ok, box, items }`, or `{ ok: false, message }` |
| `queueProblems`, `stepsIn`, `catchUpOf`, `CATCH_UP`, `NOMINAL_FRAME`, `MIN_FRAME` | the queue bound, shared with kit/run |
| `CLOCKS`, `CLOCK_DEFAULT`, `reachOf`, `viewAddress`, `PAGE`, `isPagePart`, `pageRuntimeFor` | what a player of the record reads |
| `formatDiagnostic(d, base?)`, `WORKBENCH_CODES` | a diagnostic as text with its sides; the codes |

**What a part's package told the kit** is read from what its modules registered: `defineUI` (views, Controls, layout), `defineRuntime` (clock and per-step maxes) and `loadPackage` (its version, which the composed record and a side print). Nothing is passed to the build.

**The composed record**, each of its fields, and the rules a run follows are in [record.md](record.md).

**Queues.** Each reliable Event wire's bound is the producer's per-step max times the most producer steps one consumer step can see (S116; [queues.js](queues.js)). The check uses the default catch-up cap of 1/15 s.

## How the check is built

| File | Holds |
|---|---|
| [grammar.js](grammar.js) | the Dialect, the shapes and slots; S122 |
| [check.js](check.js) | the order of the analysis, the composed record and the plan |
| [parts.js](parts.js), [report.js](report.js) | each held Program as plain data (`ctx.programs` and the kit-only `held(ctx)`), handles as ends, where a diagnostic goes |
| [frames.js](frames.js), [edges.js](edges.js), [replan.js](replan.js) | the frame graph |
| [wire-check.js](wire-check.js), [wires.js](wires.js), [param-wires.js](param-wires.js) | one wire |
| [cover.js](cover.js), [members.js](members.js) | `.wireEach` and `.leave` |
| [whole.js](whole.js), [queues.js](queues.js), [clock.js](clock.js) | required inputs, loops, queues, the clocks |
| [page.js](page.js), [auto-wire.js](auto-wire.js) | the page's Controls; which are automatic, `.hide`, S121, S129, S130 |
| [view-controls.js](view-controls.js), [place.js](place.js), [stack.js](stack.js) | what a view may play, the tree, a stack's placement |

- **A broken part stops the workbench's checks** (kit/define): fix the parts' own diagnostics first, and the wires are judged then.
- **The check reads only what its calls accepted.** A value the shapes or handles refused has its B code; the check skips it and says nothing more. A handle of a same-named Program that is not a part (kit/define's `isStray`) is such a value: its call is not judged against the part of that name.
- Diagnostics are placed with `ctx.error`'s `at`: a wire's at its `.wire` or `.wireEach`, an edge's at `.edge`, a part's at `.part`, an automatic wire's and S129 at the (second) part's `.part`, a loop's at its first wire, `.hide`'s at it, the clock's at `.clock`, the tree's at `.show` with the place in the tree, the name's and S121 at the opening.

## Codes

| Code | When |
|---|---|
| B002 | two parts of one name; a Program handed to `.part` twice |
| B003 | a handle of a Program not handed to `.part`; a port, frame, param or view the part lacks; a member that names a Program that is no part; a read of `$` |
| B004 | text where a handle goes; the wrong kind of handle; a malformed option, edge or tree; `hits` outside a stack; `.wireEach` of an `each` family |
| B005, B006 | no `.show`; a second `.show` or `.clock` |
| B017, B020 | the file does not return its workbench; a Program handed to nothing |
| S102 | a name that is no address; a part named `page` or as a generated view is; a part that is itself a workbench; an option on a param wire; overflow on a value wire; a second `.wireEach` of one family; a `.hide` of an input no Control plays or a page wire feeds, or of one input twice |
| S111 | a page Control there is none of: no part declares it; `page.out["<part>.<control>"]` for a Control `<part>` does not declare, or declares part-local (no input); `page.out.<control>` into a part without one, when no part shares the name |
| S112 to S115 | an input wired twice; a required input unwired (a warning for an example run alone, `presetOf`, whose input reads its seam type's zero); a part wired to itself; a loop with no delayed wire |
| S116, S117, S118 | a queue that can overflow (a warning with a policy or on a page wire); param wires in a loop; a warning: a param wire fed at a rate |
| S119, S121 | one shared Control declared two ways; a warning: one key bound by two Controls the file's wires take, or by two of one part |
| S122, S123 | `.clock("audio")`; `.clock("none")` beside a part that must tick |
| S124 to S127 | wired and left; `.leave` of no `to` member; warnings: a member uncovered, `.wireEach` of nothing |
| S128 | a part's `clock(record)` cannot be read: it throws, is no tick, frame or demand clock, or its tick is no simple fraction |
| S129, S130 | one key claimed by two parts' Controls, one of them automatic; a warning: a page wire that only repeats the automatic one |
| S201 to S208 | seams that do not fit (S206 a warning) |
| S251 to S257 | frames with no path, two paths that disagree, an edge that cannot be made |
| S301 | a handle read as a value (kit/define's) |
| S405 | a view placed twice; a part with no views inside a tree; a stacked view with no frame, or one that is not 2-D |

S101, S103, S104 and S120 are retired, and their numbers are not used again.

## Traps

None yet.
